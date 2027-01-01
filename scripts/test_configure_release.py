import unittest
from pathlib import Path

from scripts.configure_release import config_for


class ReleaseConfigTests(unittest.TestCase):
    def test_scopes_and_updater(self):
        for package in ["dmg", "nsis", "msi", "appimage", "deb"]:
            with self.subTest(package=package):
                cfg = config_for(package, " pubkey\n", "https://releases.localiosound.com/")
                auto = package in {"dmg", "nsis", "appimage"}
                self.assertEqual(cfg["bundle"]["createUpdaterArtifacts"], auto)
                self.assertEqual("plugins" in cfg, auto)
                if auto:
                    self.assertEqual(cfg["plugins"]["updater"], {
                        "pubkey": "pubkey",
                        "endpoints": ["https://releases.localiosound.com/releases/latest.json"],
                    })
                self.assertEqual("windows" in cfg["bundle"], package in {"msi", "nsis"})
                if package in {"msi", "nsis"}:
                    hook = cfg["bundle"]["windows"]["signCommand"]
                    self.assertEqual(hook["cmd"], "pwsh.exe")
                    self.assertEqual(hook["args"][-2:], ["-FilePath", "%1"])
                    self.assertEqual(Path(hook["args"][-3]), Path(__file__).resolve().with_name("sign_windows.ps1"))
                    self.assertNotIn("-VerifyOnly", hook["args"])

    def test_incomplete_configuration_fails(self):
        for package, key, url in [("nsis", "", "https://example.com"),
                                  ("exe", "key", "https://example.com"),
                                  ("msi", "key", "http://example.com")]:
            with self.assertRaises(ValueError):
                config_for(package, key, url)
