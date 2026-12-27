#!/usr/bin/env python3
"""Verify the live Studio release and enable JSON CORS on its Bunny Pull Zone if needed."""

import json
import os
import time
import urllib.error
import urllib.parse
import urllib.request

CDN = "https://releases.localiosound.com"
ORIGIN = "https://studio.localiosound.com"
CATALOG = CDN + "/releases/latest/downloads.json"
UPDATES = CDN + "/releases/latest.json"
ZONE_URL = "https://api.bunny.net/pullzone/7264978"


def fetch_json(url, *, headers=None, data=None):
    request = urllib.request.Request(url, data=data, headers=headers or {})
    with urllib.request.urlopen(request, timeout=30) as response:
        body = response.read(2_000_000)
        return (json.loads(body) if body.strip() else None), response.headers


def verify_catalog(version):
    catalog, headers = fetch_json(CATALOG, headers={"Origin": ORIGIN})
    if catalog.get("version") != version:
        raise ValueError(f"Expected download catalog {version}")
    return headers.get("Access-Control-Allow-Origin") in (ORIGIN, "*")


def enable_json_cors(key):
    headers = {"AccessKey": key, "Content-Type": "application/json"}
    zone, _ = fetch_json(ZONE_URL, headers=headers)
    if zone.get("Name") != "localiosound-releases" or not any(
        hostname.get("Value") == "releases.localiosound.com"
        for hostname in zone.get("Hostnames", [])
    ):
        raise ValueError("The configured Bunny Pull Zone is not the Studio release zone")
    existing = zone.get("AccessControlOriginHeaderExtensions") or []
    extensions = list(existing)
    if not any(ext.lower().lstrip(".") == "json" for ext in extensions):
        extensions.append("json")
    if not zone.get("EnableAccessControlOriginHeader") or extensions != existing:
        fetch_json(
            ZONE_URL,
            headers=headers,
            data=json.dumps({
                "EnableAccessControlOriginHeader": True,
                "AccessControlOriginHeaderExtensions": extensions,
            }).encode(),
        )
    purge = "https://api.bunny.net/purge?url=" + urllib.parse.quote(CATALOG, safe="")
    fetch_json(purge, headers=headers, data=b"")


def wait_for_catalog(version, *, require_cors=False):
    for _ in range(10):
        try:
            cors = verify_catalog(version)
            if cors or not require_cors:
                return cors
        except (urllib.error.URLError, ValueError):
            pass
        time.sleep(3)
    raise SystemExit("Studio download catalog is not available with the expected version and CORS.")


def main():
    if os.environ["BUNNY_CDN_URL"].rstrip("/") != CDN:
        raise SystemExit("The release URL must match the deployed Studio website.")
    version = os.environ["RELEASE_VERSION"].removeprefix("v")
    if not wait_for_catalog(version):
        key = os.environ.get("BUNNY_API_KEY", "").strip()
        if not key:
            raise SystemExit("CORS is missing, and BUNNY_API_KEY is unavailable.")
        enable_json_cors(key)
        wait_for_catalog(version, require_cors=True)
    updater, _ = fetch_json(UPDATES)
    expected = {"darwin-aarch64", "windows-x86_64", "linux-x86_64"}
    if updater.get("version") != version or set(updater.get("platforms", {})) != expected:
        raise SystemExit("Production updater manifest has an unexpected version or platforms.")
    print(f"Bunny CDN serves both {version} manifests. Browser CORS is enabled for Studio.")


if __name__ == "__main__":
    main()
