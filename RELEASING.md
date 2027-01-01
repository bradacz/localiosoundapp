# Releasing LocalioSound Studio via Bunny.net Storage

LocalioSound Studio distributes cross-platform installers and signed **Tauri 2 in-app auto-updates** directly from **Bunny.net Storage + Pull Zone CDN**.

### Production infrastructure
- **GitHub Repository:** `https://github.com/bradacz/localiosoundapp` (`PUBLIC` — free GitHub Actions for macOS, Windows, and Linux)
- **Storage Zone:** `localiosound-releases` (region `DE` / Frankfurt, host `storage.bunnycdn.com`)
- **Pull Zone CDN:** `localiosound-releases.b-cdn.net`
- **Custom Domain:** `https://releases.localiosound.com` (Cloudflare DNS-only `CNAME`, Bunny Free Let's Encrypt SSL + Force SSL enabled)
- **GitHub Variables & Secrets:** all configured (`BUNNY_CDN_URL`, `BUNNY_STORAGE_ZONE`, `BUNNY_STORAGE_HOST`, `TAURI_UPDATER_PUBKEY`, `BUNNY_STORAGE_ACCESS_KEY`, `TAURI_SIGNING_PRIVATE_KEY`)
- Keep an encrypted backup of the active updater key and store its passphrase separately. Never commit either one.

The Studio website loads the installer index from
`https://releases.localiosound.com/releases/latest/downloads.json`. Its buttons link directly to the
versioned files on Bunny CDN. Permit `https://studio.localiosound.com` to read JSON on the Pull Zone
with CORS. Tauri reads the separate `/releases/latest.json` feed.

Production builds set the package type independently for DMG, NSIS, MSI, AppImage and DEB. DMG, NSIS
and AppImage contain the updater endpoint and public key. MSI and DEB use external updates. Tauri
signatures authenticate application updates and are separate from operating system code signing.

---

## 1. Bunny.net Storage & Pull Zone Setup (Reference)

1. Create a **Storage Zone** in Bunny.net (e.g., `localiosound-releases`), choosing your primary region (e.g., Frankfurt `DE` → host `storage.bunnycdn.com`, or region-specific host like `ny.storage.bunnycdn.com`).
2. Create a **Pull Zone** linked to that Storage Zone.
   - Option A: Use a custom domain (recommended), e.g., `https://releases.localiosound.com`.
   - Option B: Use the default Bunny CDN URL, e.g., `https://localiosound-releases.b-cdn.net`.
3. Copy your credentials:
   - **Storage Zone Password** (under *FTP & API Access* — NOT the main account API key) → used for `BUNNY_STORAGE_ACCESS_KEY`.
4. Enable CORS for JSON. In the `localiosound-releases` pull zone, set the
   `StudioReleaseManifests` edge rule to match **any** of these request URLs.

   - `https://releases.localiosound.com/releases/latest.json`
   - `https://releases.localiosound.com/releases/latest/downloads.json`
   - `https://releases.localiosound.com/releases/v*/downloads.json`
   - `https://releases.localiosound.com/releases/v*/SHA256SUMS.txt`

   Override the CDN cache time to **15 seconds** and the browser Cache-Control header to
   `no-store, max-age=0`. Keep long caching for immutable packages and signatures.
   The workflow uses the storage credential alone. Bunny refreshes expired metadata on request.
   The [live cache test](https://github.com/bradacz/localiosoundapp/actions/runs/53126674185)
   warmed two disposable URLs, overwrote their contents and verified automatic refresh and cleanup.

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
| `APPLE_CERTIFICATE` / `APPLE_CERTIFICATE_PASSWORD` / `APPLE_SIGNING_IDENTITY` / `APPLE_ID` / `APPLE_PASSWORD` / `APPLE_TEAM_ID` | Optional | macOS code signing & notarization |

---

## 4. Bunny.net Storage Layout

`scripts/publish_bunny.py` uploads files strictly in order (binaries first, mutable manifests last) so users never see a broken update pointer:

```text
releases/
├── latest.json                         # Tauri v2 updater manifest (updated last)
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

### Studio 1.2.1 distribution record

The [Windows signing run](https://github.com/bradacz/localiosoundapp/actions/runs/53119802467)
produced the following Authenticode installers for Localio Labs s.r.o.

| Published file | SHA-256 |
|---|---|
| `LocalioSound-Studio_1.2.1_x64-signed-setup.exe` | `9422253d139818020b27aa03af5cc85c0c02fd8ea143c33daee14d31c488a9eb` |
| `LocalioSound-Studio_1.2.1_x64_en-US-signed.msi` | `0c83ee0a962464ad2e73c5219b7928b3829c40302845ece079dd97c58e6290ae` |

Both installer catalogs and the Windows updater now use the signed builds. The updater
signature covers the signed EXE. The original filenames remain available for older
cached manifests. The macOS download is the notarized DMG. Use a new version for the next release.

The one-time migration completed its uploads and verification. Bunny rejected the API
cache purge, so the two URLs ending in `v1.2.1/downloads.json` and `v1.2.1/SHA256SUMS.txt`
were refreshed from the dashboard. Both were then verified against the published files.
Regular releases use new versioned paths and the short cache lifetime of the latest feeds.

## 5. Cutting a Release

1. Make the release version agree in Cargo, Tauri and the frontend. Verify it with `python3 scripts/check_versions.py --tag v1.1.0`.
2. Run [Studio signed distribution](.github/workflows/release.yml) from an approved commit. Keep
   `publish_to_bunny` off during validation. On a public repository, CI artifacts can be public
   too, so use a private repository for rehearsals.
3. Check all five installers and three updater artifacts. Verify the signed update on an isolated
   client, including rejection of an altered download. The publisher rejects incomplete releases.
4. To release publicly, run the workflow on `main` with `publish_to_bunny` on. The publication job
   checks the existing version's checksum file directly on Storage before writing. Retrying the
   same artifacts is safe. For changed builds, increment the version to give them fresh URLs.
   The job uploads installers and signatures before switching the two manifest URLs. It saves the
   exact upload metadata in `published-manifests`, including the publication timestamp.
   The public check retries the four canonical URLs and requires an exact match, the browser cache
   policy, catalog CORS and valid package lengths. If it times out, check the edge rule and compare
   the public responses with the upload before attempting another publication.
5. After release, check both manifests and the links on Studio. Confirm CORS with an
   `Origin: https://studio.localiosound.com` request to the downloads manifest and compare the
   downloaded files to `SHA256SUMS.txt`.

---

## 6. Local Dry-Run Testing

```bash
python3 -m unittest scripts/test_publish_bunny.py scripts/test_bunny_cache.py

python3 scripts/publish_bunny.py \
  --artifacts-dir ./release-artifacts \
  --version v1.0.0 \
  --cdn-url https://releases.localiosound.com \
  --out-dir ./release-manifests \
  --dry-run
```

## 7. Windows Authenticode

Windows releases require the **Public Trust** profile `studio-public` on the Azure Artifact Signing
account `localiolabsstudio` in Poland Central. Keep the signer role scoped to that single profile.
The only identity used by the signing job is `id-localiosound-signing` in `rg-localiosound-signing`.
A release needs an approved organization validation and a valid certificate profile.

- The GitHub environment `windows-signing` must allow only the `main` branch. It holds the non-secret
  variables `AZURE_CLIENT_ID`, `AZURE_TENANT_ID` and `AZURE_SUBSCRIPTION_ID`. Use a federated credential
  scoped to this repository's immutable OIDC subject with the suffix `:environment:windows-signing`.
  Azure stores the signing key. Never upload an Azure password or signing key to GitHub.
- The manual **Check Windows signing connection** workflow bundles a disposable test executable into
  MSI and NSIS installers without Azure access. It checks that the Windows signing hook rejects the
  unsigned app, installers and NSIS uninstaller. A separate job verifies the federated login without
  checking out the repository. Neither job signs files, publishes artifacts or tests profile permissions.
- During release, unprivileged Windows jobs compile separate NSIS and MSI inputs. These intermediate
  executables expire after one day and must never be distributed. A separate main-only job runs Tauri
  bundling with the x64 Microsoft signing library and a timestamp. It checks the inner executable, the
  NSIS uninstaller, the final installer and the expected publisher. NSIS also requires an updater signature
  over the signed installer. Failed or missing checks block publication.
- For an Authenticode test without uploads, run **Qualify Windows signatures for Studio 1.2.1**
  manually on main. It checks pinned SHA-256 hashes of both published installers and their embedded
  apps before Azure login, then uses real signatures to repackage the apps on disposable Windows
  runners. It verifies the new installers, embedded apps and NSIS uninstaller. Only select
  `export_installers` when preparing a public release. This also signs the final EXE for Tauri
  and exports the verified files as GitHub artifacts for seven days, without changing Bunny.
  **Studio signed distribution** uploads GitHub artifacts
  even when Bunny publication is disabled.
- Before distribution, test the actual release packages separately.
  Check the publisher and timestamp on both installers, the installed executable and the NSIS uninstaller
  on a clean Windows system. SmartScreen may still warn on a new download.
