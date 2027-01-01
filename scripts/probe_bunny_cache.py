"""Probe only the two disposable metadata files. Never read or write release feeds."""
from hashlib import sha256
from http.client import HTTPSConnection, HTTPException
import os
import re
import time

STORAGE = "storage.bunnycdn.com"
CDN = "releases.localiosound.com"
FILES = ("downloads.json", "SHA256SUMS.txt")
TTL = 15


def request(path, method="GET", body=None, *, public=False):
    # HTTPSConnection does not follow redirects. Never send the key to the CDN.
    host = CDN if public else STORAGE
    headers = {} if public else {"AccessKey": os.environ["BUNNY_STORAGE_ACCESS_KEY"]}
    target = path if public else "/localiosound-releases" + path
    if body is not None:
        headers["Content-Type"] = "application/json" if path.endswith(".json") else "text/plain"
        headers["Checksum"] = sha256(body).hexdigest().upper()
    for attempt in range(3):
        conn = HTTPSConnection(host, timeout=12)
        try:
            conn.request(method, target, body, headers)
            response = conn.getresponse()
            status = response.status
            if status == 404 and not public and method in ("GET", "DELETE"):
                return None
            if status == 200 or (method != "GET" and status in (201, 202, 204)):
                data = response.read(2048)
                if public:
                    parts = {s.strip().lower() for s in response.getheader("Cache-Control", "").split(",")}
                    if not {"no-store", "max-age=0"} <= parts:
                        raise RuntimeError(f"Missing no-store, max-age=0 at {path}")
                    state = response.getheader("CDN-Cache", "").upper()
                    label = state if state in ("HIT", "MISS", "REVALIDATED", "BYPASS") else "other"
                    print(f"{path} CDN {label}, no-store, max-age=0")
                return data
            if status < 500 and status not in (408, 429):
                raise RuntimeError(f"{host} {method} {path} HTTP {status}")
        except (HTTPException, OSError):
            pass
        finally:
            conn.close()
        time.sleep(1 + attempt)
    raise RuntimeError(f"{host} {method} {path} failed after retries")


def probe():
    if (os.getenv("GITHUB_REPOSITORY") != "bradacz/localiosoundapp" or
            os.getenv("GITHUB_REF") != "refs/heads/main" or
            os.getenv("GITHUB_EVENT_NAME") != "workflow_dispatch" or
            not os.getenv("BUNNY_STORAGE_ACCESS_KEY")):
        raise RuntimeError("Requires manual dispatch on Studio main with the storage credential")
    run = os.getenv("GITHUB_RUN_ID", "") + "-" + os.getenv("GITHUB_RUN_ATTEMPT", "")
    if not re.fullmatch(r"[1-9][0-9]*-[1-9][0-9]*", run):
        raise RuntimeError("Invalid run ID or attempt")
    prefix = f"/releases/v0.0.0-cache-probe-{run}/"
    bodies = {}
    for phase in ("first", "second"):
        data = ('{"probe":"' + run + '","phase":"' + phase + '"}\n').encode()
        bodies[phase] = {prefix + FILES[0]: data,
                         prefix + FILES[1]: (sha256(data).hexdigest() + "  downloads.json\n").encode()}
    first, second = bodies["first"], bodies["second"]
    if any(request(path) is not None for path in first):
        raise RuntimeError("Probe paths must both be unused")

    touched = []
    try:
        for path, body in first.items():
            touched.append(path)  # Also clean up if the PUT succeeded but its response timed out.
            request(path, "PUT", body)
            for _ in range(2):
                if request(path, public=True) != body:
                    raise RuntimeError(f"Unexpected initial CDN content at {path}")
        for path, body in second.items():
            if request(path) != first[path]:
                raise RuntimeError(f"Unexpected origin change at {path}")
            request(path, "PUT", body)
            if request(path) != body:
                raise RuntimeError(f"Overwrite failed at {path}")
        # No query parameter, cache bypass, alternate hostname, or purge.
        started = time.monotonic()
        time.sleep(TTL + 2)
        for _ in range(8):
            if all(request(path, public=True) == data for path, data in second.items()):
                print(f"Both canonical URLs refreshed after {time.monotonic() - started:.1f}s")
                return
            time.sleep(3)
        raise RuntimeError("Stale public probe metadata after the release cache interval")
    finally:
        failed = []
        for path in touched:
            try:
                current = request(path)
                if current is not None:
                    if current not in (first[path], second[path]):
                        raise RuntimeError("Changed probe content")
                    request(path, "DELETE")
                    if request(path) is not None:
                        raise RuntimeError("Probe still exists")
                print("Verified absent from storage", path)
            except Exception:
                failed.append(path)
        if failed:
            raise RuntimeError("Check probe cleanup at " + ", ".join(failed))


if __name__ == "__main__":
    probe()
