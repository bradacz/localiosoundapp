# Releasing LocalioSound Studio via Bunny.net Storage

LocalioSound Studio distributes cross-platform installers and signed **Tauri 2 in-app auto-updates** directly from **Bunny.net Storage + Pull Zone CDN**.

### Live Production Infrastructure (Configured)
- **GitHub Repository:** `https://github.com/bradacz/localiosoundapp` (`PUBLIC` — free GitHub Actions for macOS, Windows, and Linux)
- **Storage Zone:** `localiosound-releases` (region `DE` / Frankfurt, host `storage.bunnycdn.com`)
- **Pull Zone CDN:** `localiosound-releases.b-cdn.net`
- **Custom Domain:** `https://releases.localiosound.com` (Cloudflare DNS-only `CNAME`, Bunny Free Let's Encrypt SSL + Force SSL enabled)
- **GitHub Variables & Secrets:** all configured (`BUNNY_CDN_URL`, `BUNNY_STORAGE_ZONE`, `BUNNY_STORAGE_HOST`, `TAURI_UPDATER_PUBKEY`, `BUNNY_STORAGE_ACCESS_KEY`, `BUNNY_API_KEY`, `TAURI_SIGNING_PRIVATE_KEY`)
- **Signing Key Backup:** private key stored locally at `~/.tauri/localiosound.key` (`0600`) — keep a secure offline backup!

---

## 1. Bunny.net Storage & Pull Zone Setup (Reference)

1. Create a **Storage Zone** in Bunny.net (e.g., `localiosound-releases`), choosing your primary region (e.g., Frankfurt `DE` → host `storage.bunnycdn.com`, or region-specific host like `ny.storage.bunnycdn.com`).
2. Create a **Pull Zone** linked to that Storage Zone.
   - Option A: Use a custom domain (recommended), e.g., `https://releases.localiosound.com`.
   - Option B: Use the default Bunny CDN URL, e.g., `https://localiosound-releases.b-cdn.net`.
3. Copy your credentials:
   - **Storage Zone Password** (under *FTP & API Access* — NOT the main account API key) → used for `BUNNY_STORAGE_ACCESS_KEY`.
   - **Account API Key** (optional, under *Account → API*) → used for `BUNNY_API_KEY` to purge cached `latest.json` and `downloads.json` right after upload.

---

## 2. Generate Tauri Updater Signing Keys (Ed25519)

Tauri verifies every downloaded update against your public key before installing.

```bash
cargo tauri signer generate -w ~/.tauri/localiosound.key
```

This creates two files:
- `~/.tauri/localiosound.key` — **private key** (keep secret! store only in GitHub Secrets as `TAURI_SIGNING_PRIVATE_KEY`).
- `~/.tauri/localiosound.key.pub` — **public key** (safe to publish! store in GitHub Variables as `TAURI_UPDATER_PUBKEY`).

> Local development (`cargo tauri dev` / `cargo tauri build`) does **not** require `TAURI_SIGNING_PRIVATE_KEY`. Signed updater artifacts are enabled only in release CI via `src-tauri/tauri.updater.conf.json`.

---

## 3. Configure GitHub Variables & Secrets

In your GitHub repository go to **Settings → Secrets and variables → Actions**:

### Repository Variables
| Name | Example | Description |
| --- | --- | --- |
| `BUNNY_CDN_URL` | `https://releases.localiosound.com` | Public HTTPS Pull Zone base URL (without trailing slash) |
| `BUNNY_STORAGE_ZONE` | `localiosound-releases` | Bunny Storage Zone name |
| `BUNNY_STORAGE_HOST` | `storage.bunnycdn.com` | Regional Bunny Storage endpoint (optional, defaults to `storage.bunnycdn.com`) |
| `TAURI_UPDATER_PUBKEY` | `dW50cnVzdGVk...` | Full text content of `~/.tauri/localiosound.key.pub` |

### Repository Secrets
| Name | Required | Description |
| --- | --- | --- |
| `BUNNY_STORAGE_ACCESS_KEY` | Yes | Storage Zone password (*FTP & API Access*) |
| `TAURI_SIGNING_PRIVATE_KEY` | Yes | Full text content of `~/.tauri/localiosound.key` |
| `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` | If set | Password protecting the private key |
| `BUNNY_API_KEY` | Optional | Account API key for automatic CDN cache purge of `latest.json` |
| `APPLE_CERTIFICATE` / `APPLE_CERTIFICATE_PASSWORD` / `APPLE_SIGNING_IDENTITY` / `APPLE_ID` / `APPLE_PASSWORD` / `APPLE_TEAM_ID` | Optional | macOS code signing & notarization |

---

## 4. Bunny.net Storage Layout

`scripts/publish_bunny.py` uploads files strictly in order (binaries first, mutable manifests last) so users never see a broken update pointer:

```text
releases/
├── latest.json                         # Tauri v2 updater manifest (updated LAST + purged)
├── latest/
│   └── downloads.json                  # Latest direct installer links + SHA-256 checksums
└── v1.0.0/
    ├── LocalioSound-Studio_1.0.0_aarch64.dmg
    ├── LocalioSound-Studio.app.tar.gz
    ├── LocalioSound-Studio.app.tar.gz.sig
    ├── LocalioSound-Studio_1.0.0_x64-setup.exe
    ├── LocalioSound-Studio_1.0.0_x64-setup.exe.sig
    ├── LocalioSound-Studio_1.0.0_x64_en-US.msi
    ├── LocalioSound-Studio_1.0.0_amd64.AppImage
    ├── LocalioSound-Studio_1.0.0_amd64.AppImage.sig
    ├── LocalioSound-Studio_1.0.0_amd64.deb
    ├── SHA256SUMS.txt
    └── downloads.json
```

---

## 5. Cutting a Release

1. Bump the version in `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml`, and `app/package.json`.
2. Commit and push a release tag:
   ```bash
   git tag v1.1.0
   git push origin v1.1.0
   ```
3. GitHub Actions ([`.github/workflows/release.yml`](.github/workflows/release.yml)) will:
   - Run all frontend, Rust, and publisher script tests.
   - Build and sign macOS (`darwin-aarch64`), Windows (`windows-x86_64`), and Linux (`linux-x86_64`) bundles with Bunny CDN endpoint + public key compiled in.
   - Upload all installers, `.sig` files, `SHA256SUMS.txt`, `downloads.json`, and `releases/latest.json` to Bunny.net Storage.
   - Purge `releases/latest.json` and `releases/latest/downloads.json` from the Bunny Pull Zone cache.

---

## 6. Local Dry-Run Testing

```bash
python3 -m unittest scripts/test_publish_bunny.py

python3 scripts/publish_bunny.py \
  --artifacts-dir ./release-artifacts \
  --version v1.0.0 \
  --cdn-url https://releases.localiosound.com \
  --out-dir ./release-manifests \
  --dry-run
```
