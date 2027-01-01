#!/usr/bin/env node
// Run after npm --prefix app run build. All requests are intercepted in an ephemeral Chrome profile.
const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const path = require('node:path');
const { chromium } = require('playwright-core');

const dist = path.resolve(__dirname, '../app/dist');
const origin = 'https://studio.test';

function tone() {
  const hz = 16000, frames = hz * 12;
  const wav = Buffer.alloc(44 + frames * 2);
  wav.write('RIFF');
  wav.writeUInt32LE(wav.length - 8, 4);
  wav.write('WAVEfmt ', 8);
  wav.writeUInt32LE(16, 16);
  wav.writeUInt16LE(1, 20);
  wav.writeUInt16LE(1, 22);
  wav.writeUInt32LE(hz, 24);
  wav.writeUInt32LE(hz * 2, 28);
  wav.writeUInt16LE(2, 32);
  wav.writeUInt16LE(16, 34);
  wav.write('data', 36);
  wav.writeUInt32LE(wav.length - 44, 40);
  for (let i = 0; i < frames; i++) wav.writeInt16LE(Math.round(1000 * Math.sin(2 * Math.PI * 220 * i / hz)), 44 + i * 2);
  return wav;
}

async function routeBuild(context) {
  const wav = tone();
  // Snapshot the build once, so a concurrent build cannot change the JS chunks mid-test.
  const files = new Map();
  for (const file of ['index.html', 'theme-init.js', ...(await fs.readdir(path.join(dist, 'assets'))).map(f => 'assets/' + f)]) {
    let body = await fs.readFile(path.join(dist, file));
    if (/^assets\/index-.*\.js$/.test(file)) {
      body = Buffer.from(body.toString().replaceAll('/Users/studio/Music/', origin + '/fixtures/'));
    }
    const contentType = { '.js': 'application/javascript', '.css': 'text/css', '.html': 'text/html' }[path.extname(file)];
    files.set('/' + file, { body, contentType });
  }
  await context.route('**/*', route => {
    const req = route.request();
    const url = new URL(req.url());
    if (url.origin !== origin) return route.abort();
    if (url.pathname.startsWith('/fixtures/')) {
      const match = /^bytes=(\d+)-(\d*)$/.exec(req.headers().range ?? '');
      const start = Number(match?.[1] || 0);
      const end = Math.min(Number(match?.[2] || wav.length - 1), wav.length - 1);
      const headers = { 'accept-ranges': 'bytes' };
      if (start > end) return route.fulfill({ status: 416, headers: { 'content-range': 'bytes */' + wav.length } });
      if (match) headers['content-range'] = 'bytes ' + start + '-' + end + '/' + wav.length;
      return route.fulfill({ status: match ? 206 : 200, headers, contentType: 'audio/wav', body: wav.subarray(start, end + 1) });
    }
    return route.fulfill(files.get(url.pathname === '/' ? '/index.html' : url.pathname) ?? { status: 404 });
  });
}

const button = (page, name) => page.getByRole('button', { name, exact: typeof name === 'string' });
async function openStudio(context, errors) {
  const page = await context.newPage();
  page.on('pageerror', e => { errors.push(e.message); console.error(e.message); });
  await page.addInitScript(() => {
    localStorage.setItem('ls.lang', 'cs');
    localStorage.setItem('ls.theme', 'dark');
    window.__lsAudioElements = [];
    window.Audio = class extends window.Audio {
      constructor(...args) { super(...args); window.__lsAudioElements.push(this); }
    };
  });
  await page.goto(origin);
  await page.getByPlaceholder(/Popište hudbu/).waitFor();
  return page;
}

async function navigation(page) {
  await page.keyboard.press('F1');
  await button(page, 'Zavřít nápovědu').click();
  await button(page, 'CS').click();
  await button(page, 'Voice Studio').waitFor();
  await button(page, 'EN').click();
  for (const [label, expected] of [['Světlý režim', 'light'], ['Tmavý režim', 'dark']]) {
    await button(page, label).click();
    await page.waitForFunction(t => document.documentElement.dataset.theme === t, expected);
  }
  await button(page, 'Knihovna').click();
  await page.getByText('Knihovna skladeb', { exact: true }).waitFor();
  await button(page, 'AI Poskytovatelé').click();
  await button(page, 'Přidat engine').waitFor();
  await button(page, 'Hlas & Dabing').click();
  console.log('PASS F1, CS/EN, light/dark, library, providers, voices');
  for (const tab of ['Video Dabing', 'Audioknihy']) {
    await button(page, tab).click();
    await page.getByRole('heading', { name: tab === 'Video Dabing' ? 'Video Dubbing Studio' : 'Audiobook Studio' }).waitFor();
    const source = page.getByLabel('Zdrojový jazyk');
    const target = page.getByLabel('Cílový jazyk');
    assert.equal(await source.inputValue(), 'cs');
    assert.equal(await target.inputValue(), 'cs');
    await source.selectOption('en');
    await target.selectOption('de');
    assert.equal(await source.inputValue(), 'en');
    assert.equal(await target.inputValue(), 'de');
  }
  await button(page, 'Vložit ukázkový text').click();
  await page.getByPlaceholder('Název knihy').fill('Test import');
  await page.locator('textarea').fill('První věta.\n\nDruhá věta.');
  await button(page, 'Rozdělit na segmenty').click();
  await page.getByText('en → de', { exact: true }).waitFor();
  assert.deepEqual(await page.locator('textarea').evaluateAll(nodes => nodes.map(n => n.value)), ['První věta.', 'Druhá věta.']);
  console.log('PASS audiobook and dub language controls, pasted text import and language persistence');
}

async function playback(page) {
  const play = page.locator('button[title="Přehrát (Mezerník)"]');
  let previous = '';
  for (const n of [0, 1]) {
    await play.nth(n).click();
    await page.waitForFunction(last => {
      const el = window.__lsAudioElements[0];
      return el && el.currentSrc && el.currentSrc !== last && !el.paused && el.currentTime > 0;
    }, previous);
    // A stale play() completion used to pause the new source immediately.
    await page.waitForTimeout(700);
    const state = await page.evaluate(() => {
      const el = window.__lsAudioElements[0];
      return { src: el.currentSrc, time: el.currentTime, paused: el.paused };
    });
    assert.ok(state.src.startsWith(origin + '/fixtures/'));
    assert.notEqual(state.src, previous);
    assert.ok(!state.paused && state.time > 0.3, JSON.stringify(state));
    previous = state.src;
  }
  console.log('PASS two consecutive take cards keep playing in slot A');
}

async function queue(page) {
  await page.getByPlaceholder(/Popište hudbu/).fill('Local browser test');
  await button(page, /^Možnosti/).click();
  await page.getByLabel('Varianty:').selectOption('2');
  await button(page, /^Možnosti/).click();
  // Keep the preview's startup data. Stub only the native IPC boundary after initial selection.
  await page.evaluate(() => {
    const jobs = [];
    const session = { id: 'sess_preview_1', title: 'Queue test', take_count: 0, approved_count: 0 };
    window.queueSmoke = { jobs, started: [], batchSizes: [] };
    window.__TAURI_INTERNALS__ = {
      convertFileSrc: value => value,
      transformCallback: () => 1,
      unregisterCallback: () => {},
      async invoke(cmd, args) {
        if (cmd === 'enqueue_generation_batch') {
          const { input } = args;
          window.queueSmoke.batchSizes.push(input.variants);
          for (let i = 1; i <= input.variants; i++) {
            jobs.push({
              id: 'variant-' + i, session_id: input.session_id, prompt: input.prompt, status: 'queued',
              variant_index: i, variant_total: input.variants, estimated_at: new Date().toISOString(),
              provider_kind: 'local', estimated_cost_unit: 'local_free', seed: i,
            });
          }
          return structuredClone(jobs);
        }
        if (cmd === 'run_generation_job') {
          window.queueSmoke.started.push(args.job_id);
          const job = jobs.find(j => j.id === args.job_id);
          job.status = 'running';
          if (job.variant_index === 1) await new Promise(resolve => { window.finishFirst = resolve; });
          job.status = 'completed';
          return { id: job.id, session_id: session.id, title_cs: job.id, title_en: job.id, duration_sec: 1, file_path: null };
        }
        if (cmd === 'list_generation_queue') return structuredClone(jobs);
        if (cmd === 'list_sessions') return [session];
        if (cmd.startsWith('list_')) return [];
        if (cmd === 'get_provider_credits') return { supported: false };
        return null;
      },
    };
  });
  await button(page, 'Generovat (×2)').click();
  await page.waitForFunction(() => !!window.finishFirst);
  await button(page, /Publikační fronta/).click();
  await button(page, 'Pozastavit další').click();
  await button(page, 'Obnovit frontu').waitFor();
  await page.evaluate(() => window.finishFirst());
  await page.getByText('completed', { exact: true }).first().waitFor();
  await page.waitForTimeout(400);
  const paused = await page.evaluate(() => window.queueSmoke);
  assert.deepEqual(paused.batchSizes, [2]);
  assert.deepEqual(paused.started, ['variant-1']);
  assert.deepEqual(paused.jobs.map(j => j.status), ['completed', 'queued']);
  await button(page, 'Obnovit frontu').click();
  await page.getByText('completed', { exact: true }).nth(1).waitFor();
  assert.deepEqual(await page.evaluate(() => window.queueSmoke.started), ['variant-1', 'variant-2']);
  console.log('PASS paused during first variant, resumed second exactly once (mock IPC)');
}

async function main() {
  const browser = await chromium.launch({
    channel: 'chrome', headless: true,
    args: ['--disable-background-networking', '--disable-sync', '--mute-audio', '--host-resolver-rules=MAP * ~NOTFOUND'],
  });
  const errors = [];
  try {
    console.log('Chrome ' + browser.version());
    const context = await browser.newContext({ viewport: { width: 1680, height: 1100 }, locale: 'cs-CZ', serviceWorkers: 'block' });
    context.setDefaultTimeout(5500);
    await routeBuild(context);
    for (const scenario of [navigation, playback, queue]) {
      const page = await openStudio(context, errors);
      try {
        await scenario(page);
        assert.deepEqual(errors, [], 'Uncaught exceptions in ' + scenario.name);
      } catch (error) {
        console.error((await page.locator('body').innerText()).slice(0, 2000));
        throw error;
      } finally {
        await page.close();
      }
    }
  } finally {
    await browser.close();
  }
}

main().catch(error => { console.error(error); process.exitCode = 1; });
