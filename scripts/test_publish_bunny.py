import hashlib
import json
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import publish_bunny  # noqa: E402


class PublishBunnyTest(unittest.TestCase):
    def _write_file(self, path: Path, content: bytes) -> str:
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(content)
        return hashlib.sha256(content).hexdigest()

    def test_normalize_version(self) -> None:
        self.assertEqual(publish_bunny.normalize_version("v1.2.3"), "1.2.3")
        self.assertEqual(publish_bunny.normalize_version("desktop-v1.2.3"), "1.2.3")
        self.assertEqual(publish_bunny.normalize_version("1.2.3-beta.1"), "1.2.3-beta.1")
        with self.assertRaises(ValueError):
            publish_bunny.normalize_version("not-a-version")

    def test_multi_platform_manifests_and_checksums(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp) / "artifacts"
            mac_sig = "untrusted comment: mac sig\nRWQmacsig==\n"
            win_sig = "untrusted comment: win sig\nRWQwinsig==\n"
            lin_sig = "untrusted comment: lin sig\nRWQlinsig==\n"

            mac_dmg_sha = self._write_file(
                root / "darwin-aarch64" / "dmg" / "LocalioSound Studio_1.2.0_aarch64.dmg",
                b"mac-dmg",
            )
            self._write_file(
                root / "darwin-aarch64" / "macos" / "LocalioSound Studio.app.tar.gz",
                b"mac-tar",
            )
            self._write_file(
                root / "darwin-aarch64" / "macos" / "LocalioSound Studio.app.tar.gz.sig",
                mac_sig.encode("utf-8"),
            )

            win_exe_sha = self._write_file(
                root / "windows-x86_64" / "nsis" / "LocalioSound Studio_1.2.0_x64-setup.exe",
                b"win-exe",
            )
            self._write_file(
                root / "windows-x86_64" / "nsis" / "LocalioSound Studio_1.2.0_x64-setup.exe.sig",
                win_sig.encode("utf-8"),
            )
            self._write_file(
                root / "windows-x86_64" / "msi" / "LocalioSound Studio_1.2.0_x64_en-US.msi",
                b"win-msi",
            )

            lin_appimage_sha = self._write_file(
                root / "linux-x86_64" / "appimage" / "LocalioSound Studio_1.2.0_amd64.AppImage",
                b"lin-appimage",
            )
            self._write_file(
                root / "linux-x86_64" / "appimage" / "LocalioSound Studio_1.2.0_amd64.AppImage.sig",
                lin_sig.encode("utf-8"),
            )
            linux_deb = root / "linux-x86_64" / "deb" / "LocalioSound Studio_1.2.0_amd64.deb"
            self._write_file(linux_deb, b"lin-deb")

            bundle = publish_bunny.build_release_bundle(
                artifacts_dir=root,
                version="desktop-v1.2.0",
                cdn_url="https://releases.localiosound.com/",
                notes="Bug fixes",
                pub_date="2026-12-25T14:00:00Z",
            )
            publish_bunny.validate_complete_release(bundle)
            linux_deb.unlink()
            without_deb = publish_bunny.build_release_bundle(
                artifacts_dir=root,
                version="1.2.0",
                cdn_url="https://releases.localiosound.com/",
                notes="",
            )
            with self.assertRaisesRegex(ValueError, "linux-x86_64 installer \\.deb"):
                publish_bunny.validate_complete_release(without_deb)

            latest = bundle["latest_manifest"]
            self.assertEqual(latest["version"], "1.2.0")
            self.assertEqual(latest["notes"], "Bug fixes")
            self.assertEqual(latest["pub_date"], "2026-12-25T14:00:00Z")
            self.assertEqual(set(latest["platforms"].keys()), {"darwin-aarch64", "windows-x86_64", "linux-x86_64"})

            self.assertEqual(
                latest["platforms"]["darwin-aarch64"]["url"],
                "https://releases.localiosound.com/releases/v1.2.0/LocalioSound-Studio.app.tar.gz",
            )
            self.assertEqual(latest["platforms"]["darwin-aarch64"]["signature"], mac_sig.rstrip("\n"))

            self.assertEqual(
                latest["platforms"]["windows-x86_64"]["url"],
                "https://releases.localiosound.com/releases/v1.2.0/LocalioSound-Studio_1.2.0_x64-setup.exe",
            )
            self.assertEqual(latest["platforms"]["windows-x86_64"]["signature"], win_sig.rstrip("\n"))

            self.assertEqual(
                latest["platforms"]["linux-x86_64"]["url"],
                "https://releases.localiosound.com/releases/v1.2.0/LocalioSound-Studio_1.2.0_amd64.AppImage",
            )
            self.assertEqual(latest["platforms"]["linux-x86_64"]["signature"], lin_sig.rstrip("\n"))

            downloads = bundle["downloads_manifest"]
            self.assertEqual(
                downloads["checksums_url"],
                "https://releases.localiosound.com/releases/v1.2.0/SHA256SUMS.txt",
            )
            mac_dl = downloads["platforms"]["darwin-aarch64"][0]
            self.assertEqual(mac_dl["sha256"], mac_dmg_sha)
            self.assertEqual(mac_dl["size_bytes"], len(b"mac-dmg"))
            self.assertIn(f"{win_exe_sha}  LocalioSound-Studio_1.2.0_x64-setup.exe", bundle["sha256sums_text"])
            self.assertIn(f"{lin_appimage_sha}  LocalioSound-Studio_1.2.0_amd64.AppImage", bundle["sha256sums_text"])

    def test_dry_run_cli(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp) / "artifacts"
            out = Path(tmp) / "out"
            self._write_file(root / "darwin-aarch64" / "LocalioSound.app.tar.gz", b"payload")
            self._write_file(root / "darwin-aarch64" / "LocalioSound.app.tar.gz.sig", b"sigdata")
            rc = publish_bunny.main(
                [
                    "--artifacts-dir",
                    str(root),
                    "--version",
                    "v1.0.1",
                    "--cdn-url",
                    "https://localiosound.b-cdn.net",
                    "--out-dir",
                    str(out),
                    "--dry-run",
                ]
            )
            self.assertEqual(rc, 0)
            latest = json.loads((out / "latest.json").read_text(encoding="utf-8"))
            self.assertEqual(latest["version"], "1.0.1")
            self.assertTrue((out / "downloads.json").is_file())
            self.assertTrue((out / "SHA256SUMS.txt").is_file())


if __name__ == "__main__":
    unittest.main()
