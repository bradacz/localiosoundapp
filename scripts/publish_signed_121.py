"""One-time, resumable migration of Studio 1.2.1 to the verified Windows installers."""

from hashlib import sha256
from http.client import HTTPSConnection, HTTPException
import json
import os
from pathlib import Path
import time
from urllib.parse import quote

CDN = "releases.localiosound.com"
STORAGE = "storage.bunnycdn.com"
ZONE = "/localiosound-releases"
VERSION = "/releases/v1.2.1/"
SUMS = VERSION + "SHA256SUMS.txt"
CATALOG = VERSION + "downloads.json"
CURRENT = "/releases/latest/downloads.json"
UPDATER = "/releases/latest.json"
EXE = "LocalioSound-Studio_1.2.1_x64-signed-setup.exe"
MSI = "LocalioSound-Studio_1.2.1_x64_en-US-signed.msi"
FILES = {
    EXE: "9422253d139818020b27aa03af5cc85c0c02fd8ea143c33daee14d31c488a9eb",
    MSI: "0c83ee0a962464ad2e73c5219b7928b3829c40302845ece079dd97c58e6290ae",
    EXE + ".sig": "6e9084abc282fce7d740f553f22ba9635416496dd291bf7c488b2d90f182b2d2",
}
# Exact reviewed before/after hashes. Any other release state blocks all writes.
CATALOG_HASHES = ("73e60c2321438d75dff940d108b7da427abbda7c5fc4495f840e95718c5bf68f",
                  "f0509891e20635b6fdb64194d5fcddaba04720393247dcc0de1466175d7507d3")
MANIFESTS = {
    SUMS: ("6b0aea43455f1916a77e5a6a0fe1b9240c75239c1b98b488b679a08b5f8b1f98",
           "a6b983e5c0cc10630e0ce7b3fe9f5a69cc20fde0dc39fc0c37e2bcbc9fb3960e"),
    CATALOG: CATALOG_HASHES,
    CURRENT: CATALOG_HASHES,
    UPDATER: ("49cd228d757e3542a8e397a99a7e6826ac6d74a174754fa55cd905ae84223fb6",
              "b2f47d0cbd862f31ef273a7987c247da7e01bfcf788cf475fb7821a6bd85c59a"),
}


def require(ok, path):
    if not ok:
        raise ValueError(f"Unexpected release data at {path}")


def digest(data):
    return sha256(data).hexdigest()


def prepare(source, files):
    for name, expected in FILES.items():
        require(digest(files[name]) == expected, name)
    rows = [dict(filename=name, url=f"https://{CDN}{VERSION}{name}",
                 size_bytes=len(files[name]), sha256=FILES[name]) for name in (EXE, MSI)]
    result = {}
    for path, (old, new) in MANIFESTS.items():
        data = source[path]
        require(digest(data) in (old, new), path)
        if digest(data) == old:
            if path == SUMS:
                data += "".join(f"{h}  {n}\n" for n, h in FILES.items()).encode()
            else:
                obj = json.loads(data)
                if path == UPDATER:
                    obj["platforms"]["windows-x86_64"].update(
                        url=rows[0]["url"], signature=files[EXE + ".sig"].decode("ascii").strip())
                else:
                    obj["platforms"]["windows-x86_64"] = rows
                data = (json.dumps(obj, indent=2) + "\n").encode()
        require(digest(data) == new, path)
        result[path] = data
    return result


def request(host, path, method="GET", body=None, optional=False):
    # No redirect following. Credentials are scoped to their respective hosts.
    headers = {}
    if host == STORAGE:
        headers["AccessKey"] = os.environ["BUNNY_STORAGE_ACCESS_KEY"]
        path = ZONE + path
    if host == "api.bunny.net":
        headers["AccessKey"] = os.environ["BUNNY_API_KEY"]
    if body is not None:
        headers["Content-Type"] = ("application/json" if path.endswith(".json") else
                                   "text/plain" if path.endswith(".txt") else "application/octet-stream")
        headers["Checksum"] = digest(body).upper()
    for attempt in range(4):
        conn = HTTPSConnection(host, timeout=90)
        try:
            conn.request(method, path, body=body, headers=headers)
            response = conn.getresponse()
            data = response.read()
            if response.status == 404 and optional:
                return None
            if response.status in (200, 201, 202, 204):
                return data
            error = RuntimeError(f"{method} {host}{path} HTTP {response.status}")
            if response.status < 500 and response.status not in (408, 429):
                raise error
            if attempt == 3:
                raise error
        except (HTTPException, OSError):
            if attempt == 3:
                raise
        finally:
            conn.close()
        time.sleep(2 ** attempt)


def publish():
    files = {name: (Path("signed") / name).read_bytes() for name in FILES}
    source = {path: request(STORAGE, path) for path in MANIFESTS}
    manifests = prepare(source, files)
    existing = {name: request(STORAGE, VERSION + name, optional=True) for name in files}
    for name, data in existing.items():
        require(data is None or data == files[name], name)
    for name, data in files.items():
        path = VERSION + name
        if existing[name] is None:
            request(STORAGE, path, "PUT", data)
        require(request(CDN, path) == data, path)
        print("Verified public file", name, digest(data))
    for path, data in manifests.items():
        if data != source[path]:
            require(request(STORAGE, path) == source[path], path)
            request(STORAGE, path, "PUT", data)
        require(request(STORAGE, path) == data, path)
        print("Verified origin", path, digest(data))


def refresh():
    # Only the versioned metadata has a long TTL. Never purge the whole zone.
    for path in (SUMS, CATALOG):
        endpoint = "/purge?url=" + quote("https://" + CDN + path, safe="")
        request("api.bunny.net", endpoint, "POST")
        print("Requested refresh", path)


def verify():
    for path, (_, expected) in MANIFESTS.items():
        for attempt in range(9):
            if digest(request(CDN, path)) == expected:
                print("Verified public manifest", path)
                break
            if attempt == 8:
                raise RuntimeError(f"Stale CDN content at {path}")
            time.sleep(5)


if __name__ == "__main__":
    import sys
    {"publish": publish, "refresh": refresh, "verify": verify}[sys.argv[1]]()
