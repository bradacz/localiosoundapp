"""Generate Tauri config for release builds and isolated Windows bundling."""
import json
import os
from pathlib import Path
from urllib.parse import urlsplit


def config_for(package, public_key, cdn):
    if package not in {"dmg", "nsis", "msi", "appimage", "deb"}:
        raise ValueError(f"Unknown release package {package!r}")
    cdn = cdn.rstrip("/")
    parsed = urlsplit(cdn)
    if parsed.scheme != "https" or not parsed.hostname or parsed.query or parsed.fragment or parsed.username:
        raise ValueError("BUNNY_CDN_URL must be an HTTPS base URL.")
    auto_update = package in {"dmg", "nsis", "appimage"}
    config = {
        "build": {"beforeBuildCommand": ""},
        "bundle": {"createUpdaterArtifacts": auto_update},
    }
    if auto_update:
        if not public_key.strip():
            raise ValueError("TAURI_UPDATER_PUBKEY is required for signed updates.")
        config["plugins"] = {"updater": {
            "pubkey": public_key.strip(),
            "endpoints": [f"{cdn}/releases/latest.json"],
        }}
    if package in {"nsis", "msi"}:
        # Tauri invokes this on the patched app and installer, and NSIS on the uninstaller.
        # Keep %1 as a standalone argument. NSIS runs from a different directory.
        hook = Path(__file__).resolve().with_name("sign_windows.ps1")
        if not hook.is_file():
            raise ValueError("Missing Windows signing hook.")
        config["bundle"]["windows"] = {"signCommand": {
            "cmd": "pwsh.exe",
            "args": ["-NoLogo", "-NoProfile", "-NonInteractive", "-File", hook.as_posix(), "-FilePath", "%1"],
        }}
    return config


if __name__ == "__main__":
    config = config_for(os.environ["PACKAGE_TYPE"], os.environ.get("TAURI_UPDATER_PUBKEY", ""),
                        os.environ["BUNNY_CDN_URL"])
    Path("src-tauri/tauri.updater.generated.conf.json").write_text(json.dumps(config), encoding="utf-8")
