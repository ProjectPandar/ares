#!/usr/bin/env bash
# Builds, tags, and prunes the versioned GHCR OCI image carrying the pinned
# OrcaSlicer v2.5.5 Nix oracle closure, official AppDir, and preset catalog so
# daily CI shards run without installing Nix or downloading the official AppImage.
set -euo pipefail

repo="$(cd "$(dirname "$0")/../.." && pwd)"
# shellcheck source=scripts/ci/oracle-image.env
source "$repo/scripts/ci/oracle-image.env"

compute_tag() {
  local hash
  hash="$(
    {
      printf 'orca_ref=%s\nnixpkgs=%s\n' "$ORCA_REF" "$ORCA_NIXPKGS_REV"
      (
        cd "$repo"
        find .github/workflows/oracles-build.yml scripts/ci/build-oracle.sh scripts/ci/oracle-image.sh scripts/ci/setup-moonraker.sh scripts/create-project-preset-catalog.mjs \
          tools/chain-probe/orca-release \
          tools/chain-probe/merged-oracle.nix \
          tools/chain-probe/merged-oracle-extra.patch \
          tools/chain-probe/seed-replay.nix \
          tools/chain-probe/plate-custom-gcodes.nix \
          tools/chain-probe/plate-custom-gcodes.patch \
          tools/chain-probe/preheat-move-durations.nix \
          tools/chain-probe/preheat-duration-oracle.patch \
          tools/chain-probe/segment-colors.nix \
          tools/chain-probe/segment-colors.patch \
          tools/chain-probe/segment-colors-oracle.hpp \
          tools/chain-probe/segment-colors \
          tools/chain-probe/preset-select.nix \
          tools/chain-probe/preset-select.patch \
          tools/chain-probe/preset-select-ams.hpp \
          tools/chain-probe/preset-select-colour.hpp \
          tools/chain-probe/preset-select-flush.hpp \
          tools/chain-probe/three-mf-import.nix \
          tools/chain-probe/three-mf-import.cpp \
          tools/chain-probe/triangle-paint.nix \
          tools/chain-probe/triangle-paint.cpp \
          tools/chain-probe/cut-groove.nix \
          tools/chain-probe/cut-groove.cpp \
          tools/chain-probe/cut-groove.patch \
          tools/chain-probe/split.nix \
          tools/chain-probe/split.cpp \
          tools/chain-probe/split.patch \
          tools/chain-probe/split-fixture.py \
          tools/chain-probe/center.nix \
          tools/chain-probe/center.cpp \
          tools/chain-probe/center.patch \
          tools/chain-probe/center-fixture.py \
          tools/chain-probe/drop.nix \
          tools/chain-probe/drop.cpp \
          tools/chain-probe/drop.patch \
          tools/chain-probe/drop-fixture.py \
          tools/chain-probe/center-multi.nix \
          tools/chain-probe/center-multi.cpp \
          tools/chain-probe/center-multi.patch \
          tools/chain-probe/center-multi-fixture.py \
          tools/chain-probe/align-front.nix \
          tools/chain-probe/align-front.cpp \
          tools/chain-probe/align-front.patch \
          tools/chain-probe/align-front-fixture.py \
          tools/chain-probe/align-back.nix \
          tools/chain-probe/align-back.cpp \
          tools/chain-probe/align-back.patch \
          tools/chain-probe/align-left-right.nix \
          tools/chain-probe/align-left-right.cpp \
          tools/chain-probe/align-left-right.patch \
          tools/chain-probe/align-center.nix \
          tools/chain-probe/align-center.cpp \
          tools/chain-probe/align-center.patch \
          tools/chain-probe/distribute.nix \
          tools/chain-probe/distribute.cpp \
          tools/chain-probe/distribute.patch \
          tools/chain-probe/distribute-fixture.py \
          tools/chain-probe/align-z.nix \
          tools/chain-probe/align-z.cpp \
          tools/chain-probe/align-z.patch \
          tools/chain-probe/align-z-fixture.py \
          tools/chain-probe/align-cross-plate.nix \
          tools/chain-probe/align-cross-plate.cpp \
          tools/chain-probe/align-cross-plate.patch \
          tools/chain-probe/align-cross-plate-fixture.py \
          tools/chain-probe/align-centerz-distributez.nix \
          tools/chain-probe/align-centerz-distributez.cpp \
          tools/chain-probe/align-centerz-distributez.patch \
          tools/chain-probe/align-centerz-distributez-fixture.py \
          tools/chain-probe/extruder-clip.nix \
          tools/chain-probe/extruder-clip.cpp \
          tools/chain-probe/extruder-clip.patch \
          tools/chain-probe/align-to-plate.nix \
          tools/chain-probe/align-to-plate.cpp \
          tools/chain-probe/align-to-plate.patch \
          tools/chain-probe/align-to-plate-fixture.py \
          tools/chain-probe/printable-auto-drop.nix \
          tools/chain-probe/printable-auto-drop.cpp \
          tools/chain-probe/printable-auto-drop.patch \
          tools/chain-probe/printable-auto-drop-fixture.py \
          tools/chain-probe/clone-selection.nix \
          tools/chain-probe/clone-selection.cpp \
          tools/chain-probe/clone-selection.patch \
          tools/chain-probe/clone-selection-fixture.py \
          tools/chain-probe/brim-ears.nix \
          tools/chain-probe/brim-ears.cpp \
          tools/chain-probe/brim-ears.patch \
          tools/chain-probe/brim-ears-cut.py \
          tools/chain-probe/export-stl.nix \
          tools/chain-probe/export-stl.cpp \
          tools/chain-probe/export-stl.patch \
          tools/chain-probe/export-stl-fixture.py \
          tools/chain-probe/export-3mf.nix \
          tools/chain-probe/export-3mf.cpp \
          tools/chain-probe/export-3mf.patch \
          tools/chain-probe/gcode-thumbnails.nix \
          tools/chain-probe/gcode-thumbnails.cpp \
          tools/chain-probe/config-rules.nix \
          tools/chain-probe/config-rules.cpp \
          tools/chain-probe/config-rules \
          tools/chain-probe/measure-probe.nix \
          tools/chain-probe/measure-probe.cpp \
          tools/chain-probe/measure-probe-cut.py \
          tools/chain-probe/toolpaths-obj.nix \
          tools/chain-probe/toolpaths-obj.cpp \
          tools/chain-probe/toolpaths-obj-3dscene.hpp \
          tools/chain-probe/toolpaths-obj-headless.py \
          tools/chain-probe/procgcode.patch \
          tools/chain-probe/procgcode-dynamics.patch \
          scripts/ci/fetch-orca-appimage.sh \
          tools/chain-probe/marker-time.patch \
          tools/chain-probe/marker-time-oracle.hpp \
          tools/chain-probe/marker-time \
          tools/chain-probe/print-statistics.patch \
          tools/chain-probe/actual-speed-profile-oracle.hpp \
          tools/chain-probe/actual-speed-profile \
          tools/chain-probe/custom-gcode-overview-oracle.hpp \
          tools/chain-probe/custom-gcode-overview \
          tools/chain-probe/role-times-oracle.hpp \
          tools/chain-probe/role-times \
          tools/chain-probe/segment-hw-oracle.hpp \
          tools/chain-probe/segment-hw \
          -type f 2>/dev/null | LC_ALL=C sort | while IFS= read -r rel; do
            printf '%s  %s\n' "$(sha256sum "$rel" | awk '{print $1}')" "$rel"
          done
      )
    } | sha256sum | cut -c1-12
  )"
  printf 'v2.5.5-%s\n' "$hash"
}

image_ref() {
  local tag
  tag="${ORACLE_IMAGE_TAG:-$(compute_tag)}"
  if [ -n "${ORACLE_IMAGE_DIGEST:-}" ]; then
    printf '%s:%s@%s\n' "$ORACLE_IMAGE_REPO" "$tag" "$ORACLE_IMAGE_DIGEST"
  else
    printf '%s:%s\n' "$ORACLE_IMAGE_REPO" "$tag"
  fi
}

stage_rootfs() {
  local variants_json="" profiles_dir="" out_dir="" appdir="" moonraker_dir="" skip_closure="0"
  while [ "$#" -gt 0 ]; do
    case "$1" in
      --variants-json) variants_json="$2"; shift 2 ;;
      --profiles) profiles_dir="$2"; shift 2 ;;
      --out) out_dir="$2"; shift 2 ;;
      --appdir) appdir="$2"; shift 2 ;;
      --moonraker-dir) moonraker_dir="$2"; shift 2 ;;
      --skip-nix-closure) skip_closure="1"; shift ;;
      *) echo "unknown arg: $1" >&2; exit 2 ;;
    esac
  done
  [ -f "$variants_json" ] || { echo "missing --variants-json" >&2; exit 2; }
  [ -d "$profiles_dir" ] || { echo "missing --profiles" >&2; exit 2; }
  [ -d "$appdir" ] || { echo "missing --appdir" >&2; exit 2; }
  [ -x "$appdir/bin/orca-slicer" ] || { echo "missing AppImage binary" >&2; exit 2; }
  [ -d "$moonraker_dir" ] || { echo "missing --moonraker-dir" >&2; exit 2; }
  for required in 4ba6fd228/metadata.py 71f9e677b/metadata.py pillow; do
    [ -e "$moonraker_dir/$required" ] || { echo "missing Moonraker asset: $required" >&2; exit 2; }
  done
  [ -n "$out_dir" ] || { echo "missing --out" >&2; exit 2; }

  rm -rf "$out_dir"
  mkdir -p "$out_dir/nix/store" "$out_dir/opt/ares-oracles/appdir" "$out_dir/opt/ares-oracles/moonraker"
  cp -a "$appdir/." "$out_dir/opt/ares-oracles/appdir/"
  chmod -R a+rX "$out_dir/opt/ares-oracles/appdir"
  cp -a "$moonraker_dir/." "$out_dir/opt/ares-oracles/moonraker/"

  # Generate read-only immutable preset catalog (source-r3).
  node "$repo/scripts/create-project-preset-catalog.mjs" \
    --profiles "$profiles_dir" \
    --out "$out_dir/opt/ares-oracles/source-r3"
  chmod -R a-w "$out_dir/opt/ares-oracles/source-r3/native"

  # Copy deduplicated Nix runtime closure and hardlink identical share/OrcaSlicer files.
  python3 - "$variants_json" "$out_dir" "$ORCA_REF" "$ORCA_NIXPKGS_REV" "$skip_closure" <<'PYEOF'
import hashlib, json, os, shutil, subprocess, sys
from pathlib import Path

variants_path, out_root, orca_ref, nixpkgs_rev, skip_closure = sys.argv[1:6]
out_root = Path(out_root)
spec = json.loads(Path(variants_path).read_text())

roots = []
for key in ("merged-oracle", "seed-replay", "plate-custom-gcodes", "preheat-move-durations",
            "segment-colors", "preset-select", "three-mf-import", "triangle-paint", "cut-groove", "split", "split-seeded", "center", "center-seeded", "drop", "drop-seeded", "center-multi", "center-multi-seeded", "align-front", "align-front-seeded", "align-back", "align-back-seeded", "align-left-right", "align-left-right-seeded", "align-center", "align-center-seeded", "distribute", "distribute-seeded", "align-z", "align-z-seeded", "extruder-clip", "extruder-clip-seeded", "align-cross-plate", "align-cross-plate-seeded", "align-centerz-distributez", "align-centerz-distributez-seeded", "align-to-plate", "align-to-plate-seeded", "printable-auto-drop", "printable-auto-drop-seeded", "clone-selection", "clone-selection-seeded", "brim-ears", "gcode-thumbnails", "config-rules", "measure-probe", "toolpaths-obj", "export-stl", "export-stl-seeded", "export-3mf", "export-3mf-seeded",
            "gdb", "patchelf", "glibcLocales"):
    if key in spec["variants"]:
        roots.append(spec["variants"][key])
roots.extend(spec.get("official_libs", []))

if skip_closure == "1":
    closure = sorted(set(roots))
else:
    closure = subprocess.check_output(["nix", "path-info", "-r", *sorted(set(roots))], text=True).splitlines()

for store_path in closure:
    src = Path(store_path)
    if not src.exists():
        raise SystemExit(f"missing store path: {store_path}")
    rel = store_path.lstrip("/")
    dst = out_root / rel
    if dst.exists() or dst.is_symlink():
        continue
    dst.parent.mkdir(parents=True, exist_ok=True)
    if src.is_symlink():
        os.symlink(os.readlink(src), dst)
    elif src.is_dir():
        shutil.copytree(src, dst, symlinks=True)
    else:
        shutil.copy2(src, dst)

# Hardlink byte-identical files across share/OrcaSlicer trees to cut OCI layer & disk size.
seen_resources = {}
dedup_bytes = 0
for key in ("merged-oracle", "seed-replay", "plate-custom-gcodes", "preheat-move-durations",
            "segment-colors", "preset-select", "triangle-paint", "cut-groove", "split", "split-seeded", "center", "center-seeded", "drop", "drop-seeded", "center-multi", "center-multi-seeded", "align-front", "align-front-seeded", "align-back", "align-back-seeded", "align-left-right", "align-left-right-seeded", "align-center", "align-center-seeded", "distribute", "distribute-seeded", "align-z", "align-z-seeded", "extruder-clip", "extruder-clip-seeded", "align-cross-plate", "align-cross-plate-seeded", "align-centerz-distributez", "align-centerz-distributez-seeded", "printable-auto-drop", "printable-auto-drop-seeded", "clone-selection", "clone-selection-seeded", "brim-ears", "config-rules", "export-stl", "export-stl-seeded", "export-3mf", "export-3mf-seeded"):
    root = spec["variants"].get(key)
    if not root:
        continue
    share_dir = out_root / root.lstrip("/") / "share" / "OrcaSlicer"
    if not share_dir.is_dir():
        continue
    for dirpath, _, filenames in os.walk(share_dir):
        for fname in filenames:
            fpath = Path(dirpath) / fname
            if fpath.is_symlink() or not fpath.is_file():
                continue
            data = fpath.read_bytes()
            key_hash = (len(data), hashlib.sha256(data).hexdigest())
            prev = seen_resources.get(key_hash)
            if prev is None:
                seen_resources[key_hash] = fpath
            else:
                parent_mode = fpath.parent.stat().st_mode
                os.chmod(fpath.parent, parent_mode | 0o200)
                try:
                    os.unlink(fpath)
                    os.link(prev, fpath)
                    dedup_bytes += len(data)
                finally:
                    os.chmod(fpath.parent, parent_mode)

def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as fh:
        for chunk in iter(lambda: fh.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()

checksums = {}
for key, store_path in sorted(spec["variants"].items()):
    base = out_root / store_path.lstrip("/")
    observers = (
        (("three-mf-import",), "three-mf-import", "3MF import"),
        (("triangle-paint",), "triangle-paint", "triangle paint"),
        (("split", "split-seeded"), "split-actions", "split"),
        (("center", "center-seeded"), "center-actions", "center"),
        (("drop", "drop-seeded"), "drop-actions", "drop"),
        (("center-multi", "center-multi-seeded"), "center-multi-actions", "center-multi"),
        (("align-front", "align-front-seeded"), "align-front-actions", "align-front"),
        (("align-back", "align-back-seeded"), "align-back-actions", "align-back"),
        (("align-left-right", "align-left-right-seeded"), "align-left-right-actions", "align-left-right"),
        (("align-center", "align-center-seeded"), "align-center-actions", "align-center"),
        (("distribute", "distribute-seeded"), "distribute-actions", "distribute"),
        (("align-z", "align-z-seeded"), "align-z-actions", "align-z"),
        (("align-cross-plate", "align-cross-plate-seeded"), "align-cross-plate-actions", "align-cross-plate"),
        (("align-centerz-distributez", "align-centerz-distributez-seeded"), "align-centerz-distributez-actions", "align-centerz-distributez"),
        (("extruder-clip", "extruder-clip-seeded"), "extruder-clip-actions", "extruder-clip"),
        (("align-to-plate", "align-to-plate-seeded"), "align-to-plate-actions", "align-to-plate"),
        (("printable-auto-drop", "printable-auto-drop-seeded"), "printable-auto-drop-actions", "printable-auto-drop"),
        (("clone-selection", "clone-selection-seeded"), "clone-selection-actions", "clone-selection"),
        (("export-stl", "export-stl-seeded"), "export-stl-actions", "export-stl"),
        (("export-3mf", "export-3mf-seeded"), "export-3mf-actions", "export-3mf"),
    )
    for keys, dirname, label in observers:
        if key not in keys:
            continue
        probe = base / "bin" / dirname
        support = base / "share" / dirname
        pin = support / "source-pin"
        if not probe.is_file() or not os.access(probe, os.X_OK) or not (support / "resources").is_dir():
            raise SystemExit(f"incomplete {label} observer package: {base}")
        if pin.read_text().strip() != orca_ref:
            raise SystemExit(f"{label} observer source pin does not match {orca_ref}")
        checksums[f"{store_path}/bin/{dirname}"] = sha256_file(probe)
        checksums[f"{store_path}/share/{dirname}/source-pin"] = sha256_file(pin)
    if key == "gcode-thumbnails":
        probe = base / "bin/gcode-thumbnail-observer"
        if not probe.is_file() or not os.access(probe, os.X_OK):
            raise SystemExit(f"incomplete gcode-thumbnails observer package: {base}")
        checksums[f"{store_path}/bin/gcode-thumbnail-observer"] = sha256_file(probe)
    if key == "brim-ears":
        probe = base / "bin/brim-ears-probe"
        support = base / "share/brim-ears-probe"
        pin = support / "source-pin"
        if not probe.is_file() or not os.access(probe, os.X_OK) or not pin.is_file():
            raise SystemExit(f"incomplete brim-ears observer package: {base}")
        if pin.read_text().strip() != orca_ref:
            raise SystemExit(f"brim-ears observer source pin does not match {orca_ref}")
        checksums[f"{store_path}/bin/brim-ears-probe"] = sha256_file(probe)
        checksums[f"{store_path}/share/brim-ears-probe/source-pin"] = sha256_file(pin)
    if key == "config-rules":
        probe = base / "bin/config-rules-actions"
        pin = base / "share/config-rules/source-pin"
        if not probe.is_file() or not os.access(probe, os.X_OK) or not pin.is_file():
            raise SystemExit(f"incomplete config-rules observer package: {base}")
        if pin.read_text().strip() != orca_ref:
            raise SystemExit(f"config-rules observer source pin does not match {orca_ref}")
        checksums[f"{store_path}/bin/config-rules-actions"] = sha256_file(probe)
        checksums[f"{store_path}/share/config-rules/source-pin"] = sha256_file(pin)
    if key == "measure-probe":
        probe = base / "bin/measure-probe"
        pin = base / "share/measure-probe/source-pin"
        if not probe.is_file() or not os.access(probe, os.X_OK) or not pin.is_file():
            raise SystemExit(f"incomplete measure-probe observer package: {base}")
        checksums[f"{store_path}/bin/measure-probe"] = sha256_file(probe)
        checksums[f"{store_path}/share/measure-probe/source-pin"] = sha256_file(pin)
    if key == "toolpaths-obj":
        probe = base / "bin/toolpaths-obj-actions"
        pin = base / "share/toolpaths-obj-actions/source-pin"
        if not probe.is_file() or not os.access(probe, os.X_OK) or not pin.is_file():
            raise SystemExit(f"incomplete toolpaths-obj observer package: {base}")
        checksums[f"{store_path}/bin/toolpaths-obj-actions"] = sha256_file(probe)
        checksums[f"{store_path}/share/toolpaths-obj-actions/source-pin"] = sha256_file(pin)
    if key == "cut-groove":
        probe = base / "bin/cut-groove"
        support = base / "share/cut-groove"
        pin = support / "source-pin"
        if not probe.is_file() or not os.access(probe, os.X_OK) or not (support / "resources").is_dir():
            raise SystemExit(f"incomplete cut-groove observer package: {base}")
        if pin.read_text().strip() != orca_ref:
            raise SystemExit(f"cut-groove observer source pin does not match {orca_ref}")
        checksums[f"{store_path}/bin/cut-groove"] = sha256_file(probe)
        checksums[f"{store_path}/share/cut-groove/source-pin"] = sha256_file(pin)
    if key in ("split", "split-seeded"):
        probe = base / "bin/split-actions"
        support = base / "share/split-actions"
        pin = support / "source-pin"
        if not probe.is_file() or not os.access(probe, os.X_OK) or not (support / "resources").is_dir():
            raise SystemExit(f"incomplete split observer package: {base}")
        if pin.read_text().strip() != orca_ref:
            raise SystemExit(f"split observer source pin does not match {orca_ref}")
        checksums[f"{store_path}/bin/split-actions"] = sha256_file(probe)
        checksums[f"{store_path}/share/split-actions/source-pin"] = sha256_file(pin)
    if key in ("center", "center-seeded"):
        probe = base / "bin/center-actions"
        support = base / "share/center-actions"
        pin = support / "source-pin"
        if not probe.is_file() or not os.access(probe, os.X_OK) or not (support / "resources").is_dir():
            raise SystemExit(f"incomplete center observer package: {base}")
        if pin.read_text().strip() != orca_ref:
            raise SystemExit(f"center observer source pin does not match {orca_ref}")
        checksums[f"{store_path}/bin/center-actions"] = sha256_file(probe)
        checksums[f"{store_path}/share/center-actions/source-pin"] = sha256_file(pin)
    if key in ("drop", "drop-seeded"):
        probe = base / "bin/drop-actions"
        support = base / "share/drop-actions"
        pin = support / "source-pin"
        if not probe.is_file() or not os.access(probe, os.X_OK) or not (support / "resources").is_dir():
            raise SystemExit(f"incomplete drop observer package: {base}")
        if pin.read_text().strip() != orca_ref:
            raise SystemExit(f"drop observer source pin does not match {orca_ref}")
        checksums[f"{store_path}/bin/drop-actions"] = sha256_file(probe)
        checksums[f"{store_path}/share/drop-actions/source-pin"] = sha256_file(pin)
    if key in ("center-multi", "center-multi-seeded"):
        probe = base / "bin/center-multi-actions"
        support = base / "share/center-multi-actions"
        pin = support / "source-pin"
        if not probe.is_file() or not os.access(probe, os.X_OK) or not (support / "resources").is_dir():
            raise SystemExit(f"incomplete center-multi observer package: {base}")
        if pin.read_text().strip() != orca_ref:
            raise SystemExit(f"center-multi observer source pin does not match {orca_ref}")
        checksums[f"{store_path}/bin/center-multi-actions"] = sha256_file(probe)
        checksums[f"{store_path}/share/center-multi-actions/source-pin"] = sha256_file(pin)
    for rel in ("bin/orca-slicer", "bin/.orca-slicer-wrapped", "bin/gdb", "bin/patchelf"):
        candidate = base / rel
        if candidate.is_file() and not candidate.is_symlink():
            checksums[f"{store_path}/{rel}"] = sha256_file(candidate)

catalog_file = out_root / "opt/ares-oracles/source-r3/catalog.json"
catalog_sha = sha256_file(catalog_file)
checksums["/opt/ares-oracles/source-r3/catalog.json"] = catalog_sha

appdir_binary = out_root / "opt/ares-oracles/appdir/bin/orca-slicer"
if not appdir_binary.is_file() or not os.access(appdir_binary, os.X_OK):
    raise SystemExit("incomplete official OrcaSlicer AppDir")
appdir_binary_sha = sha256_file(appdir_binary)
checksums["/opt/ares-oracles/appdir/bin/orca-slicer"] = appdir_binary_sha

moonraker_root = out_root / "opt/ares-oracles/moonraker"
moonraker_files = sorted(path for path in moonraker_root.rglob("*") if path.is_file() and not path.is_symlink())
if not moonraker_files:
    raise SystemExit("staged Moonraker assets are empty")
for path in moonraker_files:
    checksums[f"/{path.relative_to(out_root).as_posix()}"] = sha256_file(path)

locale_archive = f"{spec['variants']['glibcLocales']}/lib/locale/locale-archive"
official_lib_dirs = [f"{p}/lib" for p in spec.get("official_libs", [])]

manifest = {
    "schema": "ares-ci-oracles-v1",
    "orca_ref": orca_ref,
    "nixpkgs_rev": nixpkgs_rev,
    "variants": spec["variants"],
    "official_libs": ":".join(official_lib_dirs),
    "locale_archive": locale_archive,
    "preset_catalog": {
        "dir": "/opt/ares-oracles/source-r3",
        "catalog": "/opt/ares-oracles/source-r3/catalog.json",
        "catalog_sha256": catalog_sha,
    },
    "appdir": "/opt/ares-oracles/appdir",
    "moonraker": {
        "root": "/opt/ares-oracles/moonraker",
        "metadata": {
            "current": "/opt/ares-oracles/moonraker/4ba6fd228/metadata.py",
            "legacy": "/opt/ares-oracles/moonraker/71f9e677b/metadata.py",
        },
        "pillow": "/opt/ares-oracles/moonraker/pillow",
    },
    "sha256": checksums,
    "closure_paths": len(closure),
    "hardlink_dedup_bytes": dedup_bytes,
}
(out_root / "opt/ares-oracles/manifest.json").write_text(json.dumps(manifest, indent=2, sort_keys=True) + "\n")
print(f"staged {len(closure)} store paths, deduped {dedup_bytes / 1048576:.1f} MiB, {len(checksums)} verified files")
PYEOF
}

build_image() {
  local staging="" image="" source_url="https://github.com/ProjectPandar/ares"
  while [ "$#" -gt 0 ]; do
    case "$1" in
      --staging) staging="$2"; shift 2 ;;
      --image) image="$2"; shift 2 ;;
      --source-url) source_url="$2"; shift 2 ;;
      *) echo "unknown arg: $1" >&2; exit 2 ;;
    esac
  done
  [ -d "$staging/opt/ares-oracles" ] || { echo "invalid --staging directory" >&2; exit 2; }
  [ -x "$staging/opt/ares-oracles/appdir/bin/orca-slicer" ] || { echo "staging is missing official OrcaSlicer AppDir" >&2; exit 2; }
  [ -n "$image" ] || { echo "missing --image" >&2; exit 2; }

  cat > "$staging/Dockerfile" <<EOF
FROM scratch
LABEL org.opencontainers.image.source="$source_url"
LABEL org.opencontainers.image.description="Pinned OrcaSlicer v2.5.5 CI oracle closure for Ares"
COPY nix /nix
COPY opt /opt
EOF
  docker buildx build --provenance=false --sbom=false --load -f "$staging/Dockerfile" -t "$image" "$staging"
}

prune_ghcr() {
  local owner="" package="ares/ci-oracles" keep="3" keep_tag="" keep_digest=""
  while [ "$#" -gt 0 ]; do
    case "$1" in
      --owner) owner="$2"; shift 2 ;;
      --package) package="$2"; shift 2 ;;
      --keep) keep="$2"; shift 2 ;;
      --keep-tag) keep_tag="$2"; shift 2 ;;
      --keep-digest) keep_digest="$2"; shift 2 ;;
      *) echo "unknown arg: $1" >&2; exit 2 ;;
    esac
  done
  [ -n "$owner" ] || { echo "missing --owner" >&2; exit 2; }
  local encoded
  encoded="$(python3 -c 'import sys, urllib.parse; print(urllib.parse.quote(sys.argv[1], safe=""))' "$package")"
  local endpoint="/orgs/$owner/packages/container/$encoded/versions"
  if ! versions="$(gh api --paginate "$endpoint" 2>/dev/null)"; then
    endpoint="/users/$owner/packages/container/$encoded/versions"
    versions="$(gh api --paginate "$endpoint")"
  fi
  VERSIONS_JSON="$versions" python3 - "$keep" "$keep_tag" "$keep_digest" <<'PYEOF' | while IFS= read -r vid; do
import json, os, sys
keep = int(sys.argv[1])
keep_tag = sys.argv[2]
keep_digest = sys.argv[3]
raw = os.environ.get("VERSIONS_JSON", "").strip()
items = sorted(json.loads(raw) if raw else [], key=lambda x: x["created_at"], reverse=True)
kept = 0
for item in items:
    tags = item.get("metadata", {}).get("container", {}).get("tags", [])
    if keep_digest and item.get("name") == keep_digest:
        kept += 1
        continue
    if keep_tag and keep_tag in tags:
        kept += 1
        continue
    if not tags:
        # Never blindly delete untagged manifests: multi-manifest OCI indexes
        # reference untagged child platform/attestation manifests by digest.
        continue
    if kept < keep:
        kept += 1
        continue
    print(item["id"])
PYEOF
    [ -n "$vid" ] || continue
    echo "Deleting stale GHCR version $vid"
    gh api --method DELETE "$endpoint/$vid" || true
  done
}

cmd="${1:-}"
shift || true
case "$cmd" in
  tag) compute_tag ;;
  ref) image_ref ;;
  stage) stage_rootfs "$@" ;;
  build) build_image "$@" ;;
  prune) prune_ghcr "$@" ;;
  *) echo "usage: oracle-image.sh <tag|ref|stage|build|prune> ..." >&2; exit 2 ;;
esac
