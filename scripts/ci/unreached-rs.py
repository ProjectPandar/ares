#!/usr/bin/env python3
"""Fail when a tracked .rs file is outside every crate's module tree."""
from __future__ import annotations

import os
import re
import subprocess
import sys
import tomllib

ROOT = os.path.abspath(sys.argv[1] if len(sys.argv) > 1 else ".")
TOKEN = re.compile(
    r'#\[path\s*=\s*"([^"]+)"\]'
    r'|\boption_modules!\s*\((?s:(.*?))\)\s*;'
    r'|include!\s*\(\s*"([^"]+)"\s*\)'
    r'|\bmod\s+([A-Za-z_][A-Za-z0-9_]*)\s*(;|\{)',
    re.S,
)

KEYWORDS = {"pub", "crate", "super", "self", "in", "as"}


def tracked() -> set[str]:
    if os.path.isdir(os.path.join(ROOT, ".git")):
        out = subprocess.run(
            ["git", "-C", ROOT, "ls-files", "crates/*.rs", "tools/*.rs"],
            capture_output=True, text=True, check=True,
        )
        return {line for line in out.stdout.splitlines() if line}
    found = set()
    for top in ("crates", "tools"):
        for base, _, files in os.walk(os.path.join(ROOT, top)):
            for name in files:
                if name.endswith(".rs"):
                    found.add(os.path.relpath(os.path.join(base, name), ROOT).replace(os.sep, "/"))
    return found


FILES = tracked()
SEEN: set[str] = set()
MISSING: list[str] = []


def norm(path: str) -> str:
    return os.path.normpath(path).replace(os.sep, "/")


def read(path: str) -> str:
    full = os.path.join(ROOT, path)
    if not os.path.isfile(full):
        MISSING.append(path)
        return ""
    with open(full, encoding="utf-8") as handle:
        return handle.read()


def walk(path: str, child_dir: str, content: str | None = None) -> None:
    path = norm(path)
    if path in SEEN:
        return
    SEEN.add(path)
    src = read(path) if content is None else content
    if content is None and not any(key in src for key in ("mod ", "#[path", "include!", "option_modules!")):
        return
    here = os.path.dirname(path)
    pending_path: str | None = None

    def current_child_dir() -> str:
        return child_dir

    for m in TOKEN.finditer(src):
        if m.group(1):
            pending_path = m.group(1)
            continue
        if m.group(2):
            body = m.group(2)
            for item in body.split(","):
                name = item.strip().split()[-1] if item.strip() else ""
                if re.fullmatch(r"[A-Za-z_][A-Za-z0-9_]*", name) and name not in KEYWORDS:
                    load_mod(here, current_child_dir(), name, None)
            continue
        if m.group(3):
            inc = norm(os.path.join(here, m.group(3)))
            walk(inc, current_child_dir())
            continue
        if m.group(4):
            name, kind = m.group(4), m.group(5)
            if kind == ";":
                load_mod(here, current_child_dir(), name, pending_path)
            pending_path = None


def load_mod(here: str, child_dir: str, name: str, explicit: str | None) -> None:
    if explicit is not None:
        path = norm(os.path.join(here, explicit))
        if path in FILES:
            walk(path, os.path.dirname(path))
        else:
            MISSING.append(f"{path}")
        return
    base = os.path.join(child_dir, name)
    for candidate, nested in ((base + ".rs", os.path.join(child_dir, name)), (os.path.join(base, "mod.rs"), base)):
        candidate = norm(candidate)
        if candidate in FILES:
            walk(candidate, nested)
            return
    # Declared modules inside files not tracked (generated/unusual) are ignored.
    if os.path.isfile(os.path.join(ROOT, base + ".rs")) or os.path.isfile(os.path.join(ROOT, base, "mod.rs")):
        return


def crate_roots() -> set[str]:
    found: set[str] = set()
    if os.path.isdir(os.path.join(ROOT, ".git")):
        listing = subprocess.run(
            ["git", "-C", ROOT, "ls-files", "crates/*Cargo.toml", "tools/*Cargo.toml"],
            capture_output=True, text=True, check=True,
        ).stdout.splitlines()
        manifests = [path for path in listing if path.endswith("Cargo.toml") and path.count("/") == 2]
    else:
        manifests = []
        for base, dirs, files in os.walk(ROOT):
            dirs[:] = [d for d in dirs if d not in {".git", "target", "web", "OrcaSlicer"}]
            if "Cargo.toml" in files:
                rel = norm(os.path.relpath(os.path.join(base, "Cargo.toml"), ROOT))
                if rel.startswith("crates/") or rel.startswith("tools/"):
                    manifests.append(rel)
    for manifest in manifests:
        crate_rel = os.path.dirname(manifest)
        with open(os.path.join(ROOT, manifest), "rb") as handle:
            cargo = tomllib.load(handle)
        found.update(_crate_roots(crate_rel, cargo))
    return found


def _crate_roots(crate_rel: str, cargo: dict) -> set[str]:
    out = set()
    lib = cargo.get("lib", {})
    if "path" in lib:
        out.add(norm(os.path.join(crate_rel, lib["path"])))
    else:
        out.add(norm(os.path.join(crate_rel, "src/lib.rs")))
    out.add(norm(os.path.join(crate_rel, "src/main.rs")))
    out.add(norm(os.path.join(crate_rel, "build.rs")))
    package = cargo.get("package", {})
    for section, sub in (("test", "tests"), ("example", "examples"), ("bench", "benches"), ("bin", "src/bin")):
        for entry in cargo.get(section, []):
            if "path" in entry:
                out.add(norm(os.path.join(crate_rel, entry["path"])))
            else:
                out.add(norm(os.path.join(crate_rel, sub, entry["name"] + ".rs")))
                out.add(norm(os.path.join(crate_rel, sub, entry["name"], "main.rs")))
    explicit: set[str] = set()
    for section, sub in (("test", "tests"), ("example", "examples"), ("bench", "benches"), ("bin", "src/bin")):
        for entry in cargo.get(section, []):
            if "path" in entry:
                explicit.add(norm(os.path.join(crate_rel, entry["path"])))
            else:
                explicit.add(norm(os.path.join(crate_rel, sub, entry["name"] + ".rs")))
                explicit.add(norm(os.path.join(crate_rel, sub, entry["name"], "main.rs")))
    for section, sub in (("test", "tests"), ("example", "examples"), ("bench", "benches"), ("bin", "src/bin")):
        if not package.get("auto" + ("bins" if section == "bin" else section + "s" if section != "bench" else "benches"), True):
            continue
        prefix = norm(os.path.join(crate_rel, sub)) + "/"
        for file in FILES:
            if not file.startswith(prefix):
                continue
            rest = file[len(prefix):]
            if "/" not in rest or (rest.count("/") == 1 and rest.endswith("/main.rs")):
                out.add(file)
    return {r for r in out if r in FILES}


for root in sorted(crate_roots()):
    if root.endswith("src/lib.rs") or root.endswith("src/main.rs") or root.endswith("build.rs") or "/tests/" in root or "/examples/" in root or "/benches/" in root or "/src/bin/" in root:
        # For an integration/root file, submodules live beside it; for src/foo.rs roots they live in src/foo/.
        stem = os.path.basename(root)
        child = os.path.dirname(root)
        if "/src/" in root and stem not in {"lib.rs", "main.rs", "build.rs"} and not root.endswith("/main.rs"):
            child = os.path.join(child, stem[:-3])
        walk(root, child)

unreached = sorted(FILES - SEEN)
for path in unreached:
    print(path)
sys.exit(1 if unreached else 0)
