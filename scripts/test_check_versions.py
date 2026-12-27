from __future__ import annotations

import json
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from check_versions import REQUIRED_HELP_TOPICS, check_repo  # noqa: E402


def _seed_desktop(root: Path, version: str = "1.0.0", omit_en_topic: str | None = None) -> None:
    (root / "src-tauri").mkdir(parents=True)
    (root / "app" / "src" / "help" / "cs").mkdir(parents=True)
    (root / "app" / "src" / "help" / "en").mkdir(parents=True)

    (root / "src-tauri" / "Cargo.toml").write_text(
        f'[package]\nname = "localiosound-desktop"\nversion = "{version}"\n',
        encoding="utf-8",
    )
    (root / "src-tauri" / "tauri.conf.json").write_text(
        json.dumps({"version": version}),
        encoding="utf-8",
    )
    (root / "app" / "package.json").write_text(
        json.dumps({"name": "app", "version": version}),
        encoding="utf-8",
    )
    (root / "app" / "package-lock.json").write_text(
        json.dumps({"name": "app", "version": version, "packages": {"": {"version": version}}}),
        encoding="utf-8",
    )

    cs_body = "\n".join(f"  {{ id: '{t}' }}," for t in REQUIRED_HELP_TOPICS)
    en_topics = [t for t in REQUIRED_HELP_TOPICS if t != omit_en_topic]
    en_body = "\n".join(f"  {{ id: '{t}' }}," for t in en_topics)
    (root / "app" / "src" / "help" / "cs" / "articles.ts").write_text(cs_body, encoding="utf-8")
    (root / "app" / "src" / "help" / "en" / "articles.ts").write_text(en_body, encoding="utf-8")


class CheckVersionsTest(unittest.TestCase):
    def test_valid_repo_and_matching_tag(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            _seed_desktop(root, "1.1.0")
            self.assertEqual(check_repo(root, tag="desktop-v1.1.0"), [])
            self.assertEqual(check_repo(root, tag="v1.1.0"), [])

    def test_detects_version_and_tag_mismatches(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            _seed_desktop(root, "1.0.0")
            (root / "src-tauri" / "tauri.conf.json").write_text(json.dumps({"version": "1.0.1"}), encoding="utf-8")
            errors = check_repo(root, tag="v1.2.0")
            self.assertTrue(any("tauri.conf.json" in e for e in errors))
            self.assertTrue(any("Release tag" in e for e in errors))

    def test_detects_missing_help_topic(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            _seed_desktop(root, "1.0.0", omit_en_topic="video-export")
            errors = check_repo(root)
            self.assertTrue(any("video-export" in e for e in errors))


if __name__ == "__main__":
    unittest.main()
