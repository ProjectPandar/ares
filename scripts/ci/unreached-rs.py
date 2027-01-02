#!/usr/bin/env python3
import os, re, subprocess, sys, tomllib

root = os.path.abspath(sys.argv[1] if len(sys.argv) > 1 else ".")
def ls(*args):
    return subprocess.run(["git", "-C", root, "ls-files", *args], capture_output=True, text=True, check=True).stdout.splitlines()

files = {p for p in ls("crates/*.rs", "tools/*.rs") if p}
seen = set()
token = re.compile(
    r'#\[path\s*=\s*"([^"]+)"\]'
    r'|\boption_modules!\s*\((?s:(.*?))\)\s*;'
    r'|include!\s*\(\s*"([^"]+)"\s*\)'
    r'|\bmod\s+([A-Za-z_][A-Za-z0-9_]*)\s*;'
)
keywords = {"pub", "crate", "super", "self", "in", "as"}

def norm(path):
    return os.path.normpath(path).replace(os.sep, "/")

def child_dir_of(path):
    if os.path.basename(path) in {"lib.rs", "main.rs", "mod.rs"}: return os.path.dirname(path)
    return norm(path)[:-3]

def load(child_dir, name):
    base = os.path.join(child_dir, name)
    if norm(base + ".rs") in files:
        walk(base + ".rs", norm(base))
    elif norm(os.path.join(base, "mod.rs")) in files:
        walk(os.path.join(base, "mod.rs"), norm(base))

def walk(path, child_dir):
    path = norm(path)
    if path in seen or path not in files: return
    seen.add(path)
    src = open(os.path.join(root, path), encoding="utf-8").read()
    if not any(k in src for k in ("mod ", "#[path", "include!", "option_modules!")): return
    here = os.path.dirname(path)
    pending = None
    for m in token.finditer(src):
        if m.group(1):
            pending = m.group(1)
        elif m.group(2) is not None:
            for item in m.group(2).split(","):
                name = item.strip().split()[-1] if item.strip() else ""
                if re.fullmatch(r"[A-Za-z_][A-Za-z0-9_]*", name) and name not in keywords:
                    load(child_dir, name)
        elif m.group(3):
            target = norm(os.path.join(here, m.group(3)))
            walk(target, child_dir_of(target))
        else:
            if pending:
                target = norm(os.path.join(here, pending))
                walk(target, os.path.dirname(target))
            else:
                load(child_dir, m.group(4))
            pending = None

def crate_roots():
    roots = set()
    for manifest in ls("crates/*Cargo.toml", "tools/*Cargo.toml"):
        if manifest.count("/") != 2:
            continue
        crate_rel = os.path.dirname(manifest)
        with open(os.path.join(root, manifest), "rb") as handle:
            cargo = tomllib.load(handle)
        lib = cargo.get("lib", {})
        roots.add(norm(os.path.join(crate_rel, lib.get("path", "src/lib.rs"))))
        roots.update({norm(os.path.join(crate_rel, "src/main.rs")), norm(os.path.join(crate_rel, "build.rs"))})
        pkg = cargo.get("package", {})
        for section, sub in (("test", "tests"), ("example", "examples"), ("bench", "benches"), ("bin", "src/bin")):
            for entry in cargo.get(section, []):
                roots.add(norm(os.path.join(crate_rel, entry["path"] if "path" in entry else os.path.join(sub, entry["name"] + ".rs"))))
                if "path" not in entry: roots.add(norm(os.path.join(crate_rel, sub, entry["name"], "main.rs")))
            auto = "bins" if section == "bin" else section + "s" if section != "bench" else "benches"
            if pkg.get("auto" + auto, True):
                prefix = norm(os.path.join(crate_rel, sub)) + "/"
                for file in files:
                    if file.startswith(prefix):
                        rest = file[len(prefix):]
                        if "/" not in rest or (rest.count("/") == 1 and rest.endswith("/main.rs")):
                            roots.add(file)
    return {r for r in roots if r in files}

for path in sorted(crate_roots()):
    walk(path, os.path.dirname(path))
unreached = sorted(files - seen)
print("\n".join(unreached))
sys.exit(1 if unreached else 0)
