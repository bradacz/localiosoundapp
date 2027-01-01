#!/usr/bin/env python3
"""Check both public Studio feeds and installer URLs without account credentials."""

import json
import os
import time
import urllib.error
import urllib.request

from publish_bunny import normalize_version, validate_complete_release

CDN = "https://releases.localiosound.com"
ORIGIN = "https://studio.localiosound.com"
CATALOG = CDN + "/releases/latest/downloads.json"
UPDATES = CDN + "/releases/latest.json"


def fetch_json(url):
    request = urllib.request.Request(url, headers={"Origin": ORIGIN})
    with urllib.request.urlopen(request, timeout=30) as response:
        return json.load(response), response.headers


def verify_release(version):
    catalog, headers = fetch_json(CATALOG)
    updater, _ = fetch_json(UPDATES)
    if catalog.get("version") != version or updater.get("version") != version:
        raise ValueError(f"Expected both manifests to serve version {version}")
    if headers.get("Access-Control-Allow-Origin") not in (ORIGIN, "*"):
        raise ValueError("The Studio download catalog is missing CORS")
    validate_complete_release({"downloads_manifest": catalog, "latest_manifest": updater})
    prefix = f"{CDN}/releases/v{version}/"
    sizes = {item["url"]: item["size_bytes"]
             for files in catalog["platforms"].values() for item in files}
    for item in updater["platforms"].values():
        sizes.setdefault(item["url"], None)
    sizes[catalog["checksums_url"]] = None
    for url, size in sizes.items():
        if not url.startswith(prefix) or "/" in url[len(prefix):]:
            raise ValueError("Unexpected release URL")
        with urllib.request.urlopen(urllib.request.Request(url, method="HEAD"), timeout=30) as response:
            length = int(response.headers.get("Content-Length", 0))
            if length <= 0 or (size is not None and length != size):
                raise ValueError(f"Invalid content length for {url}")


def main():
    if os.environ["BUNNY_CDN_URL"].rstrip("/") != CDN:
        raise SystemExit("The release URL must match the deployed Studio website.")
    version = normalize_version(os.environ["RELEASE_VERSION"])
    # The StudioReleaseManifests edge rule expires both pointers after 15s.
    # Retry both together, since the two URLs may be cached at different times.
    for attempt in range(12):
        try:
            verify_release(version)
        except (urllib.error.URLError, TimeoutError, ValueError) as err:
            if attempt == 11:
                raise SystemExit(f"Studio release verification failed: {err}") from err
            time.sleep(3)
        else:
            print(f"Bunny CDN serves both {version} manifests, CORS and all packages.")
            return


if __name__ == "__main__":
    main()
