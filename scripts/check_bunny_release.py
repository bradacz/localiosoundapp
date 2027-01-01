#!/usr/bin/env python3
"""Wait for the four canonical Studio metadata URLs and check the package links."""

import argparse
import http.client
import json
import os
import time
import urllib.request
from pathlib import Path

from publish_bunny import normalize_version, validate_complete_release

CDN = "https://releases.localiosound.com"
ORIGIN = "https://studio.localiosound.com"
CATALOG = CDN + "/releases/latest/downloads.json"
UPDATES = CDN + "/releases/latest.json"


def fetch_metadata(url, expected=None):
    request = urllib.request.Request(url, headers={"Origin": ORIGIN})
    with urllib.request.urlopen(request, timeout=30) as response:
        data = response.read()
        directives = {part.strip().lower() for part in response.headers.get("Cache-Control", "").split(",")}
        if not {"no-store", "max-age=0"} <= directives:
            raise ValueError(f"Missing StudioReleaseManifests cache settings at {url}")
        if url == CATALOG and response.headers.get("Access-Control-Allow-Origin") not in (ORIGIN, "*"):
            raise ValueError("The Studio download catalog is missing CORS")
    if expected is not None and data != expected:
        raise ValueError(f"CDN content differs from the publication at {url}")
    return data


def verify_release(version, expected=None):
    prefix = f"{CDN}/releases/v{version}/"
    expected = expected or {}
    catalog_bytes = fetch_metadata(CATALOG, expected.get("downloads.json"))
    catalog = json.loads(catalog_bytes)
    updater = json.loads(fetch_metadata(UPDATES, expected.get("latest.json")))
    if catalog.get("version") != version or updater.get("version") != version:
        raise ValueError(f"Expected both manifests to serve version {version}")
    fetch_metadata(prefix + "downloads.json", catalog_bytes)
    if catalog["checksums_url"] != prefix + "SHA256SUMS.txt":
        raise ValueError("Unexpected checksum URL")
    sums = fetch_metadata(catalog["checksums_url"], expected.get("SHA256SUMS.txt"))
    checksum_lines = set(sums.decode("utf-8").splitlines())
    validate_complete_release({"downloads_manifest": catalog, "latest_manifest": updater})
    sizes = {}
    for files in catalog["platforms"].values():
        for item in files:
            if f"{item['sha256']}  {item['filename']}" not in checksum_lines:
                raise ValueError(f"Checksum list differs from the catalog for {item['filename']}")
            sizes[item["url"]] = item["size_bytes"]
    for item in updater["platforms"].values():
        sizes.setdefault(item["url"], None)
    for url, size in sizes.items():
        if not url.startswith(prefix) or "/" in url[len(prefix):]:
            raise ValueError("Unexpected release URL")
        with urllib.request.urlopen(urllib.request.Request(url, method="HEAD"), timeout=30) as response:
            length = int(response.headers.get("Content-Length", 0))
            if length <= 0 or (size is not None and length != size):
                raise ValueError(f"Invalid content length for {url}")


def wait_for_release(version, expected, attempts=21, interval=4):
    # Read the same URLs as real clients, without bypassing the CDN cache.
    for attempt in range(attempts):
        try:
            verify_release(version, expected)
            return
        except (OSError, http.client.HTTPException, ValueError, KeyError) as err:
            if attempt + 1 == attempts:
                raise SystemExit(f"Studio release verification failed: {err}") from err
            print(f"Waiting for the public release ({attempt + 1}/{attempts}): {err}", flush=True)
            time.sleep(interval)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--expected-dir", type=Path, help="Manifests written by the actual upload step")
    args = parser.parse_args()
    if os.environ["BUNNY_CDN_URL"].rstrip("/") != CDN:
        raise SystemExit("The release URL must match the deployed Studio website.")
    version = normalize_version(os.environ["RELEASE_VERSION"])
    expected = None
    if args.expected_dir:
        expected = {name: (args.expected_dir / name).read_bytes()
                    for name in ("latest.json", "downloads.json", "SHA256SUMS.txt")}
    wait_for_release(version, expected)
    print(f"Bunny CDN serves all four {version} metadata files, CORS and all packages.")


if __name__ == "__main__":
    main()
