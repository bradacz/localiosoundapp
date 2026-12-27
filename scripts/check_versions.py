#!/usr/bin/env python3
"""Verify single-source version parity and mandatory bilingual Help topics."""

from __future__ import annotations

import argparse
import json
import re
import sys
from pathlib import Path

REQUIRED_HELP_TOPICS = (
    "first-track",
    "providers-credits",
    "prompts-style-dna",
    "playback-selection",
    "editing-processing",
    "video-export",
    "library-curator",
    "projects-files",
    "account-privacy",
    "updates-troubleshooting",
    "keyboard-shortcuts",
)


def strip_tag_prefix(raw: str) -> str:
    v = raw.strip()
    for prefix in ("desktop-v", "v"):
        if v.startswith(prefix):
            return v[len(prefix) :]
    return v


def read_cargo_version(cargo_toml: Path) -> str:
    text = cargo_toml.read_text(encoding="utf-8")
    in_package = False
    for line in text.splitlines():
        stripped = line.strip()
        if stripped.startswith("["):
            in_package = stripped == "[package]"
            continue
        if in_package:
            m = re.match(r'^version\s*=\s*"([^"]+)"', stripped)
            if m:
                return m.group(1)
    raise ValueError(f"Could not find [package].version in {cargo_toml}")


def extract_help_ids(articles_ts: Path) -> set[str]:
    text = articles_ts.read_text(encoding="utf-8")
    return set(re.findall(r"""\bid\s*:\s*['"]([a-z0-9-]+)['"]""", text))


def check_repo(desktop_root: Path, tag: str | None = None) -> list[str]:
    errors: list[str] = []

    cargo_toml = desktop_root / "src-tauri" / "Cargo.toml"
    tauri_conf = desktop_root / "src-tauri" / "tauri.conf.json"
    pkg_json = desktop_root / "app" / "package.json"
    pkg_lock = desktop_root / "app" / "package-lock.json"

    try:
        cargo_ver = read_cargo_version(cargo_toml)
    except Exception as exc:  # noqa: BLE001
        return [str(exc)]

    if tauri_conf.is_file():
        tc_ver = json.loads(tauri_conf.read_text(encoding="utf-8")).get("version")
        if tc_ver != cargo_ver:
            errors.append(f"tauri.conf.json version {tc_ver!r} != Cargo.toml {cargo_ver!r}")
    else:
        errors.append(f"Missing {tauri_conf}")

    if pkg_json.is_file():
        pj_ver = json.loads(pkg_json.read_text(encoding="utf-8")).get("version")
        if pj_ver != cargo_ver:
            errors.append(f"app/package.json version {pj_ver!r} != Cargo.toml {cargo_ver!r}")
    else:
        errors.append(f"Missing {pkg_json}")

    if pkg_lock.is_file():
        pl_data = json.loads(pkg_lock.read_text(encoding="utf-8"))
        pl_ver = pl_data.get("version")
        root_pkg_ver = pl_data.get("packages", {}).get("", {}).get("version")
        if pl_ver != cargo_ver:
            errors.append(f"app/package-lock.json version {pl_ver!r} != Cargo.toml {cargo_ver!r}")
        if root_pkg_ver is not None and root_pkg_ver != cargo_ver:
            errors.append(f"app/package-lock.json packages[''].version {root_pkg_ver!r} != Cargo.toml {cargo_ver!r}")

    if tag is not None:
        tag_ver = strip_tag_prefix(tag)
        if tag_ver != cargo_ver:
            errors.append(f"Release tag version {tag!r} ({tag_ver!r}) != Cargo.toml {cargo_ver!r}")

    for lang in ("cs", "en"):
        articles = desktop_root / "app" / "src" / "help" / lang / "articles.ts"
        if not articles.is_file():
            errors.append(f"Missing help articles file: {articles}")
            continue
        found = extract_help_ids(articles)
        missing = [t for t in REQUIRED_HELP_TOPICS if t not in found]
        if missing:
            errors.append(f"Missing required {lang} help topics: {', '.join(missing)}")

    return errors


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Verify LocalioSound Studio version & help parity.")
    parser.add_argument(
        "--desktop-root",
        type=Path,
        default=Path(__file__).resolve().parent.parent,
        help="Path to desktop root directory",
    )
    parser.add_argument("--tag", default=None, help="Optional release tag to compare against Cargo.toml")
    args = parser.parse_args(argv)

    errors = check_repo(args.desktop_root, tag=args.tag)
    if errors:
        for err in errors:
            print(f"ERROR: {err}", file=sys.stderr)
        return 1
    print(f"OK: versions and {len(REQUIRED_HELP_TOPICS)} CS/EN help topics verified.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
