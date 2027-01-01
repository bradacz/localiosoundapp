import contextlib
import io
import json
import sys
import tempfile
import unittest
import urllib.error
from pathlib import Path
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import check_bunny_release as check  # noqa: E402
import publish_bunny as publish  # noqa: E402


class BunnyCacheTest(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        root = Path(tmp.name)
        for platform, names in {
            "darwin-aarch64": ["Studio.dmg", "Studio.app.tar.gz"],
            "windows-x86_64": ["Studio.exe", "Studio.msi"],
            "linux-x86_64": ["Studio.AppImage", "Studio.deb"],
        }.items():
            (root / platform).mkdir()
            for name in names:
                file = root / platform / name
                file.write_bytes(b"test")
                if name.lower().endswith(publish.REQUIRED_UPDATES[platform]):
                    (file.parent / (name + ".sig")).write_bytes(b"signature")
        self.version = "1.2.3"
        self.bundle = publish.build_release_bundle(root, self.version, check.CDN, notes="fresh")
        publish.validate_complete_release(self.bundle)
        publish.write_manifests(self.bundle, root / "expected")
        self.expected = {p.name: p.read_bytes() for p in (root / "expected").iterdir()}
        prefix = check.CDN + "/releases/v1.2.3/"
        self.versioned = prefix + "downloads.json"
        self.sums = prefix + "SHA256SUMS.txt"
        self.metadata = {
            check.CATALOG: self.expected["downloads.json"],
            check.UPDATES: self.expected["latest.json"],
            self.versioned: self.expected["downloads.json"],
            self.sums: self.expected["SHA256SUMS.txt"],
        }
        self.headers = {"Access-Control-Allow-Origin": check.ORIGIN, "Cache-Control": "no-store, max-age=0"}
        self.out = io.StringIO()
        silence = contextlib.redirect_stdout(self.out)
        silence.__enter__()
        self.addCleanup(silence.__exit__, None, None, None)

    def public(self, req, timeout):
        url = req.full_url
        self.assertNotIn("?", url)
        self.assertFalse(req.has_header("Accesskey"))
        if req.get_method() == "HEAD":
            response = io.BytesIO()
            response.headers = {"Content-Length": "4"}
        else:
            response = io.BytesIO(self.metadata[url])
            response.headers = self.headers
        return response

    def test_same_version_stale_then_fresh_on_each_canonical_url(self):
        for url, fresh in self.metadata.items():
            with self.subTest(url=url):
                self.metadata[url] = fresh.replace(b"fresh", b"stale") if url != self.sums else fresh[::-1]
                with patch("urllib.request.urlopen", side_effect=self.public), \
                        patch.object(check.time, "sleep", side_effect=lambda _: self.metadata.update({url: fresh})) as delay:
                    check.wait_for_release(self.version, self.expected, attempts=2)
                    delay.assert_called_once()

    def test_both_catalogs_match_each_other_but_not_publication(self):
        stale = self.metadata[check.CATALOG].replace(b"fresh", b"stale")
        self.metadata[check.CATALOG] = self.metadata[self.versioned] = stale
        with patch("urllib.request.urlopen", side_effect=self.public), patch.object(check.time, "sleep") as delay:
            with self.assertRaisesRegex(SystemExit, "CDN content differs"):
                check.wait_for_release(self.version, self.expected, attempts=3)
            self.assertEqual(delay.call_count, 2)

    def test_wrong_signature_in_updater_of_same_version(self):
        data = json.loads(self.metadata[check.UPDATES])
        data["platforms"]["windows-x86_64"]["signature"] = "old-signature"
        self.metadata[check.UPDATES] = (json.dumps(data, indent=2) + "\n").encode()
        with patch("urllib.request.urlopen", side_effect=self.public):
            with self.assertRaisesRegex(ValueError, "latest.json"):
                check.verify_release(self.version, self.expected)

    def test_browser_cache_and_cors(self):
        with patch("urllib.request.urlopen", side_effect=self.public):
            with patch.dict(self.headers, {"Cache-Control": "max-age=2592000"}):
                with self.assertRaisesRegex(ValueError, "cache settings"):
                    check.verify_release(self.version, self.expected)
            with patch.dict(self.headers, {"Access-Control-Allow-Origin": "https://example.org"}):
                with self.assertRaisesRegex(ValueError, "CORS"):
                    check.verify_release(self.version, self.expected)
            self.metadata[self.sums] = b"old"
            with self.assertRaisesRegex(ValueError, "Checksum list"):
                check.verify_release(self.version)

    def upload(self):
        publish.publish_bundle(self.bundle, "storage.bunnycdn.com", "localiosound-releases", "test-only")

    def test_storage_unauthorized_and_file_reuse_block_all_writes(self):
        with patch.object(publish, "_http_with_retry") as http:
            http.side_effect = urllib.error.HTTPError("storage", 401, "Unauthorized", {}, None)
            with self.assertRaises(urllib.error.HTTPError):
                self.upload()
            http.side_effect = None
            http.return_value = (200, b"other hashes")
            with self.assertRaisesRegex(ValueError, "different files"):
                self.upload()
            self.assertEqual([c.args[0].get_method() for c in http.call_args_list], ["GET", "GET"])

    def test_new_release_and_identical_retry_publish_expected_metadata_without_purge(self):
        for existing in (False, True):
            writes = {}
            def storage(req, timeout):
                self.assertEqual(req.host, "storage.bunnycdn.com")
                self.assertEqual(req.get_header("Accesskey"), "test-only")
                if req.get_method() == "GET":
                    if not existing:
                        raise urllib.error.HTTPError(req.full_url, 404, "Not Found", {}, None)
                    return self.expected["SHA256SUMS.txt"]
                self.assertEqual(req.get_method(), "PUT")
                writes[req.selector.split("/localiosound-releases", 1)[1]] = req.data
                return b""

            def send(req, timeout):
                response = io.BytesIO(storage(req, timeout))
                response.status = 200
                return response

            with self.subTest(existing=existing), patch("urllib.request.urlopen", side_effect=send):
                self.upload()
                self.assertEqual(list(writes)[-2:], ["/releases/latest/downloads.json", "/releases/latest.json"])
                for url, data in self.metadata.items():
                    self.assertEqual(writes[url[len(check.CDN):]], data)


if __name__ == "__main__":
    unittest.main()
