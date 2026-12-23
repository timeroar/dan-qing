#!/usr/bin/env python3
"""Generate, verify, and stage third-party dependency notices for DanQing.

Usage:
  python3 scripts/check_notices.py --write
  python3 scripts/check_notices.py --check
  python3 scripts/check_notices.py --stage <output-dir>
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
DEPS_FILE = ROOT / "licenses" / "DEPENDENCIES.txt"
REQUIRED_FILES = [
    "LICENSE",
    "LICENSE-COMMERCIAL.md",
    "NOTICE",
    "THIRD_PARTY.md",
    "REBUILD.md",
    "licenses/DEPENDENCIES.txt",
    "licenses/GPUI-Apache-2.0.txt",
    "licenses/Lucide.txt",
    "licenses/MPL-2.0.txt",
]
FORBIDDEN_PATH_RE = re.compile(r"(/workspace/|/home/|/Users/|[A-Za-z]:\\)")
LICENSE_FILE_RE = re.compile(r"^(LICENSE|LICENCE|NOTICE|COPYING)([._-].*)?$", re.IGNORECASE)


def load_metadata() -> dict:
    proc = subprocess.run(
        ["cargo", "metadata", "--locked", "--format-version", "1"],
        cwd=ROOT,
        check=True,
        capture_output=True,
        text=True,
        encoding="utf-8",
    )
    return json.loads(proc.stdout)


def load_lock_checksums() -> dict[tuple[str, str], str]:
    text = (ROOT / "Cargo.lock").read_text(encoding="utf-8")
    checksums: dict[tuple[str, str], str] = {}
    name = version = None
    for raw in text.splitlines():
        line = raw.strip()
        if line == "[[package]]":
            name = version = None
        elif line.startswith('name = "'):
            name = line.split('"', 2)[1]
        elif line.startswith('version = "'):
            version = line.split('"', 2)[1]
        elif line.startswith('checksum = "') and name and version:
            checksums[(name, version)] = line.split('"', 2)[1]
    return checksums


def external_packages(meta: dict) -> list[dict]:
    pkgs = [p for p in meta["packages"] if p.get("source")]
    pkgs.sort(key=lambda p: (p["name"].lower(), p["name"], p["version"]))
    return pkgs


def format_inventory(pkgs: list[dict]) -> str:
    lines = [
        "# DanQing Locked Third-Party Dependency Inventory",
        "# Generated from Cargo.lock via: python3 scripts/check_notices.py --write",
        f"# Total external locked crates: {len(pkgs)}",
        "# Format: <name> <version> | <SPDX license> | <upstream source URL>",
        "",
    ]
    for p in pkgs:
        lic = p.get("license") or f"FILE:{p.get('license_file') or 'UNKNOWN'}"
        url = (
            p.get("repository")
            or p.get("homepage")
            or f"https://crates.io/crates/{p['name']}/{p['version']}"
        )
        lines.append(f"{p['name']} {p['version']} | {lic} | {url}")
    return "\n".join(lines) + "\n"


def mpl_packages(pkgs: list[dict]) -> list[dict]:
    return [p for p in pkgs if "MPL-2.0" in (p.get("license") or "")]


def check_all(meta: dict, pkgs: list[dict], check_docs: bool = True) -> None:
    expected = format_inventory(pkgs)
    if not DEPS_FILE.is_file():
        raise SystemExit(f"Missing {DEPS_FILE.relative_to(ROOT)}; run with --write first.")
    actual = DEPS_FILE.read_text(encoding="utf-8")
    if actual != expected:
        raise SystemExit(
            "licenses/DEPENDENCIES.txt is out of date with Cargo.lock. "
            "Review license changes and run: python3 scripts/check_notices.py --write"
        )
    if FORBIDDEN_PATH_RE.search(actual):
        raise SystemExit("Forbidden local path found in licenses/DEPENDENCIES.txt")

    if check_docs:
        missing = [rel for rel in REQUIRED_FILES if not (ROOT / rel).is_file()]
        if missing:
            raise SystemExit(f"Missing required notice files: {', '.join(missing)}")
        tp_text = (ROOT / "THIRD_PARTY.md").read_text(encoding="utf-8")
        for p in mpl_packages(pkgs):
            needle = f"{p['name']}-{p['version']}.crate"
            if needle not in tp_text:
                raise SystemExit(f"MPL-2.0 crate {p['name']} {p['version']} missing from THIRD_PARTY.md")


def build_third_party_notices(pkgs: list[dict], out_path: Path) -> None:
    chunks = [
        "DanQing Third-Party Upstream License & Notice Collection",
        "========================================================",
        "",
    ]
    for p in pkgs:
        manifest = p.get("manifest_path")
        if not manifest:
            continue
        crate_dir = Path(manifest).parent
        if not crate_dir.is_dir():
            continue
        lic_files = sorted(
            f for f in crate_dir.iterdir() if f.is_file() and LICENSE_FILE_RE.match(f.name)
        )
        if not lic_files:
            continue
        lic = p.get("license") or "see text"
        chunks.append(f"--- {p['name']} {p['version']} ({lic}) ---")
        for lf in lic_files:
            text = lf.read_text(encoding="utf-8", errors="replace").strip()
            chunks.append(f"[{lf.name}]")
            chunks.append(text)
            chunks.append("")
    out_path.write_text("\n".join(chunks) + "\n", encoding="utf-8")


def find_or_fetch_crate(name: str, version: str, expected_sha256: str, dest: Path) -> None:
    filename = f"{name}-{version}.crate"
    cargo_home = Path(os.environ.get("CARGO_HOME", Path.home() / ".cargo"))
    cache_root = cargo_home / "registry" / "cache"
    if cache_root.is_dir():
        for candidate in cache_root.rglob(filename):
            if candidate.is_file():
                data = candidate.read_bytes()
                if hashlib.sha256(data).hexdigest() == expected_sha256:
                    dest.write_bytes(data)
                    return

    url = f"https://static.crates.io/crates/{name}/{filename}"
    with urllib.request.urlopen(url, timeout=60) as resp:
        data = resp.read()
    digest = hashlib.sha256(data).hexdigest()
    if digest != expected_sha256:
        raise SystemExit(
            f"SHA-256 mismatch for {filename}: expected {expected_sha256}, got {digest}"
        )
    dest.write_bytes(data)


def stage_release(meta: dict, pkgs: list[dict], out_dir: Path, include_mpl_sources: bool) -> None:
    check_all(meta, pkgs, check_docs=True)
    out_dir.mkdir(parents=True, exist_ok=True)
    lic_dir = out_dir / "licenses"
    lic_dir.mkdir(parents=True, exist_ok=True)

    for rel in ("LICENSE", "LICENSE-COMMERCIAL.md", "NOTICE", "THIRD_PARTY.md", "REBUILD.md"):
        shutil.copy2(ROOT / rel, out_dir / rel)
    for rel in (
        "licenses/DEPENDENCIES.txt",
        "licenses/GPUI-Apache-2.0.txt",
        "licenses/Lucide.txt",
        "licenses/MPL-2.0.txt",
    ):
        shutil.copy2(ROOT / rel, out_dir / rel)

    build_third_party_notices(pkgs, lic_dir / "Third-party.txt")

    if include_mpl_sources:
        checksums = load_lock_checksums()
        mpl_dir = lic_dir / "mpl-sources"
        mpl_dir.mkdir(parents=True, exist_ok=True)
        sum_lines = []
        for p in mpl_packages(pkgs):
            key = (p["name"], p["version"])
            sha = checksums.get(key)
            if not sha:
                raise SystemExit(f"Missing Cargo.lock checksum for MPL-2.0 crate {key}")
            fname = f"{p['name']}-{p['version']}.crate"
            find_or_fetch_crate(p["name"], p["version"], sha, mpl_dir / fname)
            sum_lines.append(f"{sha}  {fname}")
        (mpl_dir / "SHA256SUMS.txt").write_text("\n".join(sum_lines) + "\n", encoding="utf-8")


def main() -> int:
    parser = argparse.ArgumentParser()
    group = parser.add_mutually_exclusive_group(required=True)
    group.add_argument("--write", action="store_true", help="Write licenses/DEPENDENCIES.txt")
    group.add_argument("--check", action="store_true", help="Verify inventory and required notice files")
    group.add_argument("--stage", type=Path, help="Stage release license bundle into directory")
    parser.add_argument("--no-mpl-sources", action="store_true", help="Skip bundling MPL-2.0 .crate sources in --stage")
    args = parser.parse_args()

    meta = load_metadata()
    pkgs = external_packages(meta)

    if args.write:
        DEPS_FILE.parent.mkdir(parents=True, exist_ok=True)
        DEPS_FILE.write_text(format_inventory(pkgs), encoding="utf-8")
        print(f"Wrote {DEPS_FILE.relative_to(ROOT)} ({len(pkgs)} crates)")
        return 0

    if args.check:
        check_all(meta, pkgs, check_docs=True)
        print(f"Notices OK ({len(pkgs)} crates, {len(mpl_packages(pkgs))} MPL-2.0 crates verified)")
        return 0

    stage_release(meta, pkgs, args.stage, include_mpl_sources=not args.no_mpl_sources)
    print(f"Staged release license bundle in {args.stage} ({len(pkgs)} crates)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
