#!/usr/bin/env python3
"""Publish LocalioSound Studio release artifacts and Tauri v2 updater manifests to Bunny.net Storage.

Stdlib-only (Python 3.10+). Uploads binaries first, then SHA256SUMS.txt,
downloads.json, and finally releases/latest.json so clients never see a broken manifest.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import sys
import time
import urllib.error
import urllib.parse
import urllib.request
from datetime import datetime, timezone
from pathlib import Path
from typing import Any

PLATFORMS = ("darwin-aarch64", "windows-x86_64", "linux-x86_64")
INSTALLER_EXTS = (".dmg", ".msi", ".exe", ".appimage", ".deb")
REQUIRED_INSTALLERS = {
    "darwin-aarch64": (".dmg",),
    "windows-x86_64": (".exe", ".msi"),
    "linux-x86_64": (".appimage", ".deb"),
}
REQUIRED_UPDATES = {
    "darwin-aarch64": ".app.tar.gz",
    "windows-x86_64": ".exe",
    "linux-x86_64": ".appimage",
}


def normalize_version(raw: str) -> str:
    v = raw.strip()
    for prefix in ("desktop-v", "v"):
        if v.startswith(prefix):
            v = v[len(prefix) :]
            break
    if not v or not re.match(r"^\d+\.\d+\.\d+(?:[-+][0-9A-Za-z.-]+)?$", v):
        raise ValueError(f"Invalid semantic version: {raw!r}")
    return v


def normalize_cdn_url(raw: str) -> str:
    url = raw.strip().rstrip("/")
    parsed = urllib.parse.urlparse(url)
    if parsed.scheme != "https" or not parsed.netloc:
        raise ValueError(f"BUNNY_CDN_URL must be an https:// URL, got: {raw!r}")
    return url


def safe_filename(name: str) -> str:
    cleaned = name.replace(" ", "-")
    cleaned = re.sub(r"[^A-Za-z0-9._+-]", "-", cleaned)
    return cleaned


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        while True:
            chunk = f.read(1024 * 1024)
            if not chunk:
                break
            h.update(chunk)
    return h.hexdigest()


def _updater_priority(platform_key: str, filename_lower: str) -> int | None:
    if platform_key == "darwin-aarch64":
        if filename_lower.endswith(".app.tar.gz"):
            return 1
        if filename_lower.endswith(".dmg"):
            return 2
    elif platform_key == "windows-x86_64":
        if filename_lower.endswith(".exe"):
            return 1
        if filename_lower.endswith(".msi"):
            return 2
        if filename_lower.endswith(".msi.zip"):
            return 3
    elif platform_key == "linux-x86_64":
        if filename_lower.endswith(".appimage"):
            return 1
        if filename_lower.endswith(".appimage.tar.gz"):
            return 2
    return None


def discover_platform_artifacts(platform_dir: Path, platform_key: str) -> dict[str, Any]:
    if not platform_dir.exists():
        return {"files": {}, "installers": [], "updater": None}

    files_to_upload: dict[str, Path] = {}
    installers: list[tuple[str, Path]] = []
    updater_candidates: list[tuple[int, str, Path, Path]] = []

    for path in sorted(p for p in platform_dir.rglob("*") if p.is_file()):
        name_lower = path.name.lower()
        if name_lower.endswith(".sig"):
            sibling = Path(str(path)[:-4])
            if not sibling.is_file():
                continue
            safe_bin = safe_filename(sibling.name)
            safe_sig = safe_filename(path.name)
            files_to_upload[safe_bin] = sibling
            files_to_upload[safe_sig] = path
            prio = _updater_priority(platform_key, sibling.name.lower())
            if prio is not None:
                updater_candidates.append((prio, safe_bin, sibling, path))
        elif any(name_lower.endswith(ext) for ext in INSTALLER_EXTS):
            safe_inst = safe_filename(path.name)
            files_to_upload[safe_inst] = path
            installers.append((safe_inst, path))

    updater = None
    if updater_candidates:
        updater_candidates.sort(key=lambda item: (item[0], item[1]))
        _, safe_bin, bin_path, sig_path = updater_candidates[0]
        updater = {
            "filename": safe_bin,
            "path": bin_path,
            "sig_path": sig_path,
            "signature": sig_path.read_text(encoding="utf-8").rstrip("\r\n"),
        }

    # Deduplicate installers by normalized filename preserving sorted order
    seen_inst: set[str] = set()
    dedup_installers: list[tuple[str, Path]] = []
    for safe_inst, path in sorted(installers, key=lambda x: x[0]):
        if safe_inst not in seen_inst:
            seen_inst.add(safe_inst)
            dedup_installers.append((safe_inst, path))

    return {
        "files": files_to_upload,
        "installers": dedup_installers,
        "updater": updater,
    }


def build_release_bundle(
    artifacts_dir: Path,
    version: str,
    cdn_url: str,
    notes: str = "",
    pub_date: str | None = None,
) -> dict[str, Any]:
    ver = normalize_version(version)
    cdn = normalize_cdn_url(cdn_url)
    published_at = pub_date or datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
    release_prefix = f"releases/v{ver}"

    uploads: list[tuple[str, Path]] = []
    seen_remote: set[str] = set()
    sha_cache: dict[Path, str] = {}

    def get_sha(p: Path) -> str:
        if p not in sha_cache:
            sha_cache[p] = sha256_file(p)
        return sha_cache[p]

    latest_platforms: dict[str, dict[str, str]] = {}
    download_platforms: dict[str, list[dict[str, Any]]] = {}
    checksum_lines: list[str] = []
    checksum_seen: set[str] = set()

    for platform_key in PLATFORMS:
        discovered = discover_platform_artifacts(artifacts_dir / platform_key, platform_key)
        for safe_name, local_path in sorted(discovered["files"].items()):
            remote_path = f"{release_prefix}/{safe_name}"
            if remote_path not in seen_remote:
                seen_remote.add(remote_path)
                uploads.append((remote_path, local_path))
            if safe_name not in checksum_seen:
                checksum_seen.add(safe_name)
                checksum_lines.append(f"{get_sha(local_path)}  {safe_name}")

        if discovered["installers"]:
            download_platforms[platform_key] = [
                {
                    "filename": safe_name,
                    "url": f"{cdn}/{release_prefix}/{urllib.parse.quote(safe_name)}",
                    "size_bytes": local_path.stat().st_size,
                    "sha256": get_sha(local_path),
                }
                for safe_name, local_path in discovered["installers"]
            ]

        updater = discovered["updater"]
        if updater is not None:
            latest_platforms[platform_key] = {
                "url": f"{cdn}/{release_prefix}/{urllib.parse.quote(updater['filename'])}",
                "signature": updater["signature"],
            }

    checksum_lines.sort(key=lambda line: line.split("  ", 1)[1])
    sha256sums_text = ("\n".join(checksum_lines) + "\n") if checksum_lines else ""

    latest_manifest = {
        "version": ver,
        "notes": notes,
        "pub_date": published_at,
        "platforms": latest_platforms,
    }
    downloads_manifest = {
        "version": ver,
        "pub_date": published_at,
        "notes": notes,
        "checksums_url": f"{cdn}/{release_prefix}/SHA256SUMS.txt",
        "platforms": download_platforms,
    }

    return {
        "version": ver,
        "cdn_url": cdn,
        "release_prefix": release_prefix,
        "uploads": uploads,
        "latest_manifest": latest_manifest,
        "downloads_manifest": downloads_manifest,
        "sha256sums_text": sha256sums_text,
    }


def _http_with_retry(req: urllib.request.Request, retries: int = 3, timeout: int = 120) -> tuple[int, bytes]:
    last_err: Exception | None = None
    for attempt in range(1, retries + 1):
        try:
            with urllib.request.urlopen(req, timeout=timeout) as resp:
                return resp.status, resp.read()
        except (urllib.error.HTTPError, urllib.error.URLError, TimeoutError, OSError) as err:
            last_err = err
            if isinstance(err, urllib.error.HTTPError) and 400 <= err.code < 500 and err.code not in (408, 429):
                raise
            if attempt < retries:
                time.sleep(1.5 * attempt)
    assert last_err is not None
    raise last_err


def storage_request(host: str, zone: str, key: str, path: str, **kwargs: Any) -> urllib.request.Request:
    encoded = "/".join(urllib.parse.quote(seg) for seg in path.lstrip("/").split("/"))
    url = f"https://{host.strip().strip('/')}/{zone.strip().strip('/')}/{encoded}"
    req = urllib.request.Request(url, **kwargs)
    req.add_unredirected_header("AccessKey", key)
    return req


def upload_bytes(
    storage_host: str,
    storage_zone: str,
    storage_key: str,
    remote_path: str,
    payload: bytes,
    content_type: str = "application/octet-stream",
) -> None:
    req = storage_request(
        storage_host, storage_zone, storage_key, remote_path,
        data=payload,
        method="PUT",
        headers={
            "Content-Type": content_type,
            "Checksum": hashlib.sha256(payload).hexdigest().upper(),
        },
    )
    status, _ = _http_with_retry(req)
    print(f"PUT {remote_path} -> HTTP {status} ({len(payload)} bytes)")


def check_immutable_paths(bundle: dict[str, Any], host: str, zone: str, key: str) -> None:
    # Read the origin directly. Asking the CDN about an unpublished version can cache a 404.
    path = f"{bundle['release_prefix']}/SHA256SUMS.txt"
    try:
        _, prior = _http_with_retry(storage_request(host, zone, key, path), timeout=30)
    except urllib.error.HTTPError as err:
        if err.code == 404:
            return
        raise
    if prior != bundle["sha256sums_text"].encode("utf-8"):
        raise ValueError(f"{path} already identifies different files. Use a new release version.")


def manifest_json(data: dict[str, Any]) -> bytes:
    return (json.dumps(data, indent=2) + "\n").encode("utf-8")


def publish_bundle(
    bundle: dict[str, Any],
    storage_host: str,
    storage_zone: str,
    storage_key: str,
) -> None:
    release_prefix = bundle["release_prefix"]
    check_immutable_paths(bundle, storage_host, storage_zone, storage_key)

    # 1. Binaries and .sig files first
    for remote_path, local_path in bundle["uploads"]:
        upload_bytes(
            storage_host,
            storage_zone,
            storage_key,
            remote_path,
            local_path.read_bytes(),
            content_type="application/octet-stream",
        )

    # 2. Checksums
    upload_bytes(
        storage_host,
        storage_zone,
        storage_key,
        f"{release_prefix}/SHA256SUMS.txt",
        bundle["sha256sums_text"].encode("utf-8"),
        content_type="text/plain; charset=utf-8",
    )

    # 3. Direct installer downloads index
    downloads_bytes = manifest_json(bundle["downloads_manifest"])
    upload_bytes(
        storage_host,
        storage_zone,
        storage_key,
        f"{release_prefix}/downloads.json",
        downloads_bytes,
        content_type="application/json; charset=utf-8",
    )
    upload_bytes(
        storage_host,
        storage_zone,
        storage_key,
        "releases/latest/downloads.json",
        downloads_bytes,
        content_type="application/json; charset=utf-8",
    )

    # 4. Tauri v2 updater manifest LAST (atomic pointer flip)
    latest_bytes = manifest_json(bundle["latest_manifest"])
    upload_bytes(
        storage_host,
        storage_zone,
        storage_key,
        "releases/latest.json",
        latest_bytes,
        content_type="application/json; charset=utf-8",
    )

    # StudioReleaseManifests handles CDN expiry for all four paths. The release
    # workflow compares the public responses with this publication's local files.
    print("Uploaded release metadata. Bunny CDN refreshes the four URLs automatically.")


def write_manifests(bundle: dict[str, Any], out_dir: Path) -> None:
    out_dir.mkdir(parents=True, exist_ok=True)
    (out_dir / "latest.json").write_bytes(manifest_json(bundle["latest_manifest"]))
    (out_dir / "downloads.json").write_bytes(manifest_json(bundle["downloads_manifest"]))
    (out_dir / "SHA256SUMS.txt").write_bytes(bundle["sha256sums_text"].encode("utf-8"))


def validate_complete_release(bundle: dict[str, Any]) -> None:
    downloads = bundle["downloads_manifest"]["platforms"]
    updates = bundle["latest_manifest"]["platforms"]
    missing = []
    for platform, required_extensions in REQUIRED_INSTALLERS.items():
        filenames = [item["filename"].lower() for item in downloads.get(platform, [])]
        for extension in required_extensions:
            if not any(filename.endswith(extension) for filename in filenames):
                missing.append(f"{platform} installer {extension}")
        updater = updates.get(platform, {})
        extension = REQUIRED_UPDATES[platform]
        if not updater.get("url", "").lower().endswith(extension) or not updater.get("signature", "").strip():
            missing.append(f"{platform} signed update {extension}")
    if missing:
        raise ValueError(f"Incomplete release: {', '.join(missing)}")


def parse_args(argv: list[str] | None = None) -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--artifacts-dir", required=True, type=Path)
    parser.add_argument("--version", required=True)
    parser.add_argument("--notes", default="")
    parser.add_argument("--cdn-url", default=os.environ.get("BUNNY_CDN_URL", ""))
    parser.add_argument("--storage-zone", default=os.environ.get("BUNNY_STORAGE_ZONE", ""))
    parser.add_argument("--storage-host", default=os.environ.get("BUNNY_STORAGE_HOST", "storage.bunnycdn.com"))
    parser.add_argument("--storage-key", default=os.environ.get("BUNNY_STORAGE_ACCESS_KEY", ""))
    parser.add_argument("--api-key", help=argparse.SUPPRESS)  # Legacy CLI option, no account key needed.
    parser.add_argument("--out-dir", type=Path, default=None)
    parser.add_argument("--dry-run", action="store_true")
    parser.add_argument("--require-complete", action="store_true", help="Require every installer and signed updater artifact.")
    return parser.parse_args(argv)


def main(argv: list[str] | None = None) -> int:
    args = parse_args(argv)
    if args.api_key:
        print("Ignoring deprecated --api-key. Bunny edge rules now refresh release metadata.", file=sys.stderr)
    if not args.cdn_url:
        print("Error: --cdn-url or BUNNY_CDN_URL is required.", file=sys.stderr)
        return 1

    bundle = build_release_bundle(
        artifacts_dir=args.artifacts_dir,
        version=args.version,
        cdn_url=args.cdn_url,
        notes=args.notes,
    )

    if args.require_complete or not args.dry_run:
        try:
            validate_complete_release(bundle)
        except ValueError as exc:
            print(f"Error: {exc}", file=sys.stderr)
            return 1

    if args.out_dir is not None:
        write_manifests(bundle, args.out_dir)

    if not bundle["uploads"]:
        print("Error: No release artifacts found under", args.artifacts_dir, file=sys.stderr)
        return 1

    if args.dry_run:
        summary = {
            "dry_run": True,
            "version": bundle["version"],
            "file_count": len(bundle["uploads"]),
            "updater_platforms": list(bundle["latest_manifest"]["platforms"].keys()),
            "download_platforms": {
                k: [item["filename"] for item in v]
                for k, v in bundle["downloads_manifest"]["platforms"].items()
            },
        }
        print(json.dumps(summary, indent=2))
        return 0

    if not args.storage_zone or not args.storage_key:
        print("Error: BUNNY_STORAGE_ZONE and BUNNY_STORAGE_ACCESS_KEY are required.", file=sys.stderr)
        return 1

    publish_bundle(
        bundle=bundle,
        storage_host=args.storage_host or "storage.bunnycdn.com",
        storage_zone=args.storage_zone,
        storage_key=args.storage_key,
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
