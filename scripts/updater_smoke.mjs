import assert from 'node:assert/strict';
import { spawn, execFileSync } from 'node:child_process';
import { createServer } from 'node:https';
import { copyFile, readFile, mkdtemp, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { once } from 'node:events';

const [target, installer, signaturePath, publicKey] = process.argv.slice(2);
assert(target && installer && signaturePath && publicKey, 'Missing updater test arguments');
const root = await mkdtemp(join(tmpdir(), 'studio-updater-'));
const ca = join(root, 'https.crt');
const caKey = join(root, 'ca.key');
const crt = join(root, 'server.crt');
const key = join(root, 'https.key');
const request = join(root, 'server.csr');
const extensions = join(root, 'extensions.ini');
const openssl = args => execFileSync('openssl', args, { stdio: 'ignore' });
openssl(['req', '-x509', '-newkey', 'rsa:2048', '-nodes', '-days', '1',
  '-subj', '/CN=Studio test CA', '-addext', 'basicConstraints=critical,CA:TRUE',
  '-addext', 'keyUsage=critical,keyCertSign,cRLSign', '-keyout', caKey, '-out', ca]);
openssl(['req', '-new', '-newkey', 'rsa:2048', '-nodes',
  '-subj', '/CN=127.0.0.1', '-keyout', key, '-out', request]);
await writeFile(extensions, 'basicConstraints=CA:FALSE\nkeyUsage=digitalSignature,keyEncipherment\nextendedKeyUsage=serverAuth\nsubjectAltName=IP:127.0.0.1\n');
openssl(['x509', '-req', '-in', request, '-CA', ca, '-CAkey', caKey, '-CAcreateserial',
  '-days', '1', '-extfile', extensions, '-out', crt]);

await copyFile(publicKey, join(root, 'updater.pub'));
await copyFile(installer, join(root, 'installer'));
const good = await readFile(installer);
const tampered = Buffer.concat([good, Buffer.from('tampered')]);
const signature = (await readFile(signaturePath, 'utf8')).trim();
if (target.startsWith('linux-')) await writeFile(join(root, 'installed.AppImage'), tampered, { mode: 0o755 });

let endpoint;
const server = createServer({ cert: await readFile(crt), key: await readFile(key) }, (req, res) => {
  const { url } = req;
  const paths = { '/latest.json': '/installer', '/tampered.json': '/modified', '/current.json': '/installer' };
  if (Object.hasOwn(paths, url)) {
    const body = JSON.stringify({
      version: url === '/current.json' ? '1.0.99' : '1.1.0',
      platforms: { [target]: { url: endpoint + paths[url], signature } },
    });
    res.writeHead(200, { 'Content-Type': 'application/json' }).end(body);
  } else if (url === '/installer' || url === '/modified') {
    const body = url === '/installer' ? good : tampered;
    res.writeHead(200, { 'Content-Type': 'application/octet-stream', 'Content-Length': body.length }).end(body);
  } else {
    res.writeHead(404).end();
  }
});
server.listen(0, '127.0.0.1');
await once(server, 'listening');
endpoint = `https://127.0.0.1:${server.address().port}`;

try {
  const proc = spawn('cargo', [
    'test', '--manifest-path', 'src-tauri/Cargo.toml',
    '--features', 'tauri/test', '--test', 'updater_smoke', '--', '--nocapture',
  ], {
    stdio: 'inherit',
    env: { ...process.env, STUDIO_TEST_ENDPOINT: endpoint, STUDIO_TEST_ROOT: root, STUDIO_TEST_TARGET: target },
  });
  const [code] = await once(proc, 'exit');
  assert.equal(code, 0);
} finally {
  server.close();
}
