#!/usr/bin/env bash
# Restores pinned OrcaSlicer v2.5.5 CI oracles from a versioned GHCR OCI image
# (zero Nix installation required), verifies every SHA-256 in manifest.json,
# writes ORCA_LIB_CACHE, and exports mode-scoped ARES_*/ORCA_* env vars.
set -euo pipefail

repo="$(cd "$(dirname "$0")/../.." && pwd)"
# shellcheck source=scripts/ci/oracle-image.env
source "$repo/scripts/ci/oracle-image.env"

mode=""
image=""
from_root=""
appdir=""
job_appdir=""
env_file="${GITHUB_ENV:-}"

while [ "$#" -gt 0 ]; do
  case "$1" in
    --mode) mode="$2"; shift 2 ;;
    --image) image="$2"; shift 2 ;;
    --from-root) from_root="$2"; shift 2 ;;
    --appdir) appdir="$2"; shift 2 ;;
    --job-appdir) job_appdir="$2"; shift 2 ;;
    --env-file) env_file="$2"; shift 2 ;;
    *) echo "unknown arg: $1" >&2; exit 2 ;;
  esac
done

case "$mode" in
  official|seeded|web) ;;
  *) echo "usage: restore-oracles.sh --mode <official|seeded|web> [--image <ref> | --from-root <dir>] [--appdir <dir>] [--job-appdir <dir>] [--env-file <path>]" >&2; exit 2 ;;
esac

root_prefix=""
if [ -n "$from_root" ]; then
  root_prefix="$(realpath "$from_root")"
else
  if [ -z "$image" ]; then
    image="$(bash "$repo/scripts/ci/oracle-image.sh" ref)"
  fi
  echo "Pulling CI oracle image: $image"
  docker pull "$image"
  cid="$(docker create "$image" /nonexistent)"
  trap 'docker rm -f "$cid" >/dev/null 2>&1 || true' EXIT
  sudo mkdir -p /nix/store /opt/ares-oracles
  docker export "$cid" | sudo tar -x -C / --no-overwrite-dir nix/store opt/ares-oracles
  docker rm -f "$cid" >/dev/null 2>&1 || true
  trap - EXIT
fi

manifest="${root_prefix}/opt/ares-oracles/manifest.json"
[ -f "$manifest" ] || { echo "missing oracle manifest: $manifest" >&2; exit 1; }

lib_cache="${RUNNER_TEMP:-${TMPDIR:-$repo/target}}/orca-parity-libs.cache"
mkdir -p "$(dirname "$lib_cache")"

python3 - "$manifest" "$root_prefix" "$repo" "$mode" "$appdir" "$job_appdir" "$lib_cache" "$ORCA_REF" <<'PYEOF' > "${env_file:-/dev/stdout}"
from concurrent.futures import ThreadPoolExecutor
import hashlib, json, os, sys, threading
from pathlib import Path

manifest_path, root_prefix, repo, mode, appdir, job_appdir, lib_cache, expected_ref = sys.argv[1:9]
data = json.loads(Path(manifest_path).read_text())

assert data.get("schema") == "ares-ci-oracles-v1", f"unexpected schema: {data.get('schema')}"
assert data.get("orca_ref") == expected_ref, f"orca_ref mismatch: {data.get('orca_ref')} != {expected_ref}"

def resolve(p: str) -> Path:
    return Path(root_prefix + p) if root_prefix else Path(p)

_tls = threading.local()

def sha256_file(path: Path) -> str:
    buf = getattr(_tls, "buf", None)
    if buf is None:
        buf = bytearray(4 << 20)
        _tls.buf = buf
        _tls.mv = memoryview(buf)
    mv = _tls.mv
    h = hashlib.sha256()
    with path.open("rb", buffering=0) as fh:
        while n := fh.readinto(buf):
            h.update(mv[:n])
    return h.hexdigest()

def verify_entry(target: str, expected: str, actual_path: Path) -> str | None:
    if not actual_path.is_file():
        return f"missing verified oracle file: {actual_path}"
    actual = sha256_file(actual_path)
    if actual != expected:
        return f"SHA-256 mismatch for {target}: expected {expected}, got {actual}"
    return None

# Fail-closed parallel verification of every checksum recorded in manifest.json.
checksums = data.get("sha256", {})
assert checksums, "manifest contains no checksums"
items = [(target, expected, resolve(target)) for target, expected in sorted(checksums.items())]
by_size = sorted(
    items,
    key=lambda entry: entry[2].stat().st_size if entry[2].is_file() else 0,
    reverse=True,
)
workers = min(len(by_size), os.cpu_count() or 4, 8)
pool = ThreadPoolExecutor(max_workers=workers)
failed = False
try:
    futures = {
        target: pool.submit(verify_entry, target, expected, actual_path)
        for target, expected, actual_path in by_size
    }
    for target, _, _ in items:
        error = futures[target].result()
        if error is not None:
            failed = True
            raise SystemExit(error)
finally:
    pool.shutdown(wait=not failed, cancel_futures=failed)

official_libs = data["official_libs"]
if root_prefix:
    official_libs = ":".join(str(resolve(d)) for d in official_libs.split(":") if d)
Path(lib_cache).write_text(official_libs)

v = data["variants"]
def vpath(name: str, sub: str = "") -> str:
    base = v[name]
    full = f"{base}/{sub}" if sub else base
    return str(resolve(full))

cut_groove_key = f"{v.get('cut-groove', '')}/bin/cut-groove"
if "cut-groove" not in v or cut_groove_key not in checksums:
    raise SystemExit("pinned oracle image is missing a verified cut-groove observer")
triangle_paint_key = f"{v.get('triangle-paint', '')}/bin/triangle-paint"
if "triangle-paint" not in v or triangle_paint_key not in checksums:
    raise SystemExit("pinned oracle image is missing a verified triangle-paint observer")

merged_wrapped_key = f"{v['merged-oracle']}/bin/.orca-slicer-wrapped"
seed_wrapped_key = f"{v['seed-replay']}/bin/.orca-slicer-wrapped"
catalog_path = str(resolve(data["preset_catalog"]["catalog"]))
locale_archive = str(resolve(data["locale_archive"]))

moonraker = data.get("moonraker")
if not moonraker:
    raise SystemExit("pinned oracle image is missing Moonraker assets")
moonraker_current = resolve(moonraker["metadata"]["current"])
moonraker_legacy = resolve(moonraker["metadata"]["legacy"])
moonraker_pillow = resolve(moonraker["pillow"])
for path in (moonraker_current, moonraker_legacy):
    if not path.is_file():
        raise SystemExit(f"missing Moonraker metadata extractor: {path}")
if not moonraker_pillow.is_dir():
    raise SystemExit(f"missing Moonraker Pillow directory: {moonraker_pillow}")

env = {
    "LC_ALL": "C",
    "LOCALE_ARCHIVE": locale_archive,
    "ORCA_LIB_CACHE": lib_cache,
    "ORCA_PATCHELF": vpath("patchelf", "bin/patchelf"),
    "ORCA_REPLAY_SEED": "0",
    "ORCA_REPLAY_BIN": vpath("seed-replay", "bin/orca-slicer"),
    "ARES_PARITY_PROJECT_PRESET_CATALOG": catalog_path,
    "ARES_PROCGCODE_BIN": vpath("merged-oracle", "bin/orca-slicer"),
    "ARES_PROCGCODE_STABLE_BIN": vpath("merged-oracle", "bin/orca-slicer"),
    "ARES_PROCGCODE_DYNAMICS_BIN": vpath("merged-oracle", "bin/orca-slicer"),
    "ARES_PROCGCODE_DYNAMICS_STABLE_BIN": vpath("merged-oracle", "bin/orca-slicer"),
    "ARES_PROCGCODE_NATIVE_BIN": vpath("merged-oracle", "bin/.orca-slicer-wrapped"),
    "ARES_PROCGCODE_NATIVE_SHA256": checksums[merged_wrapped_key],
    "ARES_PROCGCODE_UPSTREAM_REV": expected_ref,
    "ARES_MARKER_TIME_BIN": vpath("merged-oracle", "bin/orca-slicer"),
    "ARES_MARKER_TIME_STABLE_BIN": vpath("merged-oracle", "bin/orca-slicer"),
    "ARES_PRINT_STATISTICS_BIN": vpath("merged-oracle", "bin/orca-slicer"),
    "ARES_ACTUAL_SPEED_PROFILE_BIN": vpath("merged-oracle", "bin/orca-slicer"),
    "ARES_CUSTOM_GCODE_OVERVIEW_BIN": vpath("merged-oracle", "bin/orca-slicer"),
    "ARES_ROLE_TIMES_BIN": vpath("merged-oracle", "bin/orca-slicer"),
    "ARES_SEGMENT_HW_BIN": vpath("merged-oracle", "bin/orca-slicer"),
    "ARES_MOONRAKER_METADATA_PY": str(moonraker_current),
    "ARES_MOONRAKER_LEGACY_METADATA_PY": str(moonraker_legacy),
    "ARES_MOONRAKER_PYTHON": sys.executable,
    "ARES_MOONRAKER_PILLOW_PATH": str(moonraker_pillow),
    "ARES_PLATE_CUSTOM_GCODES_BIN": vpath("plate-custom-gcodes", "bin/orca-slicer"),
    "ARES_KSR_INITIALIZED_BIN": vpath("seed-replay", "bin/orca-slicer"),
    "ARES_KSR_INITIALIZED_BIN_SHA256": checksums[f"{v['seed-replay']}/bin/orca-slicer"],
    "ARES_KSR_INITIALIZED_NATIVE_BIN": vpath("seed-replay", "bin/.orca-slicer-wrapped"),
    "ARES_KSR_INITIALIZED_NATIVE_SHA256": checksums[seed_wrapped_key],
    "ARES_KSR_INITIALIZED_RESOURCES_DIR": vpath("seed-replay", "share/OrcaSlicer"),
    "ARES_ORCA_SEEDED_BIN": f"{repo}/scripts/orca-seeded-parity.sh",
    "ARES_ORCA_SEEDED_NATIVE_BIN": vpath("seed-replay", "bin/.orca-slicer-wrapped"),
    "ARES_ORCA_SEEDED_NATIVE_SHA256": checksums[seed_wrapped_key],
    "ARES_ORCA_SEEDED_RESOURCES_DIR": vpath("seed-replay", "share/OrcaSlicer"),
    "ARES_ORCA_CUT_GROOVE_BIN": vpath("cut-groove", "bin/cut-groove"),
    "ARES_TRIANGLE_PAINT_BIN": vpath("triangle-paint", "bin/triangle-paint"),
    "ARES_PRIMITIVES_BIN": vpath("primitives", "bin/primitives-probe"),
}
if "measure-probe" not in v or f"{v['measure-probe']}/bin/measure-probe" not in checksums:
    raise SystemExit("pinned oracle image is missing a verified measure-probe observer")
env["ARES_ORCA_MEASURE_BIN"] = vpath("measure-probe", "bin/measure-probe")

if "calibration" in v and f"{v['calibration']}/bin/calibration-probe" in checksums:
    env["ARES_CALIBRATION_BIN"] = vpath("calibration", "bin/calibration-probe")


if "brim-ears" not in v or f"{v['brim-ears']}/bin/brim-ears-probe" not in checksums:
    raise SystemExit("pinned oracle image is missing a verified brim-ears observer")
env["ARES_ORCA_BRIM_EARS_BIN"] = vpath("brim-ears", "bin/brim-ears-probe")
config_rules_probe = "config-rules"
if config_rules_probe not in v or f"{v[config_rules_probe]}/bin/config-rules-actions" not in checksums:
    raise SystemExit("pinned oracle image is missing a verified config-rules observer")
env["ARES_ORCA_CONFIG_RULES_BIN"] = vpath(config_rules_probe, "bin/config-rules-actions")

if mode in ("official", "seeded"):
    probe = "three-mf-import"
    if probe not in v or f"{v[probe]}/bin/{probe}" not in checksums:
        raise SystemExit("pinned oracle image is missing a verified 3MF import observer")
    env["ARES_ORCA_THREE_MF_IMPORT_BIN"] = vpath(probe, f"bin/{probe}")
    split_probe = "split" if mode == "official" else "split-seeded"
    if split_probe not in v or f"{v[split_probe]}/bin/split-actions" not in checksums:
        raise SystemExit(f"pinned oracle image is missing a verified {split_probe} observer")
    env["ARES_ORCA_SPLIT_BIN"] = vpath(split_probe, "bin/split-actions")
    center_probe = "center" if mode == "official" else "center-seeded"
    if center_probe not in v or f"{v[center_probe]}/bin/center-actions" not in checksums:
        raise SystemExit(f"pinned oracle image is missing a verified {center_probe} observer")
    env["ARES_ORCA_CENTER_BIN"] = vpath(center_probe, "bin/center-actions")
    drop_probe = "drop" if mode == "official" else "drop-seeded"
    if drop_probe not in v or f"{v[drop_probe]}/bin/drop-actions" not in checksums:
        raise SystemExit(f"pinned oracle image is missing a verified {drop_probe} observer")
    env["ARES_ORCA_DROP_BIN"] = vpath(drop_probe, "bin/drop-actions")
    printable_probe = "printable-auto-drop" if mode == "official" else "printable-auto-drop-seeded"
    if printable_probe not in v or f"{v[printable_probe]}/bin/printable-auto-drop-actions" not in checksums:
        raise SystemExit(f"pinned oracle image is missing a verified {printable_probe} observer")
    env["ARES_ORCA_PRINTABLE_AUTO_DROP_BIN"] = vpath(printable_probe, "bin/printable-auto-drop-actions")
    clone_probe = "clone-selection" if mode == "official" else "clone-selection-seeded"
    if clone_probe not in v or f"{v[clone_probe]}/bin/clone-selection-actions" not in checksums:
        raise SystemExit(f"pinned oracle image is missing a verified {clone_probe} observer")
    env["ARES_ORCA_CLONE_SELECTION_BIN"] = vpath(clone_probe, "bin/clone-selection-actions")
    export_stl_probe = "export-stl" if mode == "official" else "export-stl-seeded"
    if export_stl_probe not in v or f"{v[export_stl_probe]}/bin/export-stl-actions" not in checksums:
        raise SystemExit(f"pinned oracle image is missing a verified {export_stl_probe} observer")
    env["ARES_ORCA_EXPORT_STL_BIN"] = vpath(export_stl_probe, "bin/export-stl-actions")
    export_3mf_probe = "export-3mf" if mode == "official" else "export-3mf-seeded"
    if export_3mf_probe not in v or f"{v[export_3mf_probe]}/bin/export-3mf-actions" not in checksums:
        raise SystemExit(f"pinned oracle image is missing a verified {export_3mf_probe} observer")
    env["ARES_ORCA_EXPORT_3MF_BIN"] = vpath(export_3mf_probe, "bin/export-3mf-actions")
    center_multi_probe = "center-multi" if mode == "official" else "center-multi-seeded"
    if center_multi_probe not in v or f"{v[center_multi_probe]}/bin/center-multi-actions" not in checksums:
        raise SystemExit(f"pinned oracle image is missing a verified {center_multi_probe} observer")
    env["ARES_ORCA_CENTER_MULTI_BIN"] = vpath(center_multi_probe, "bin/center-multi-actions")
    align_front_probe = "align-front" if mode == "official" else "align-front-seeded"
    if align_front_probe not in v or f"{v[align_front_probe]}/bin/align-front-actions" not in checksums:
        raise SystemExit(f"pinned oracle image is missing a verified {align_front_probe} observer")
    env["ARES_ORCA_ALIGN_FRONT_BIN"] = vpath(align_front_probe, "bin/align-front-actions")
    align_back_probe = "align-back" if mode == "official" else "align-back-seeded"
    if align_back_probe not in v or f"{v[align_back_probe]}/bin/align-back-actions" not in checksums:
        raise SystemExit(f"pinned oracle image is missing a verified {align_back_probe} observer")
    env["ARES_ORCA_ALIGN_BACK_BIN"] = vpath(align_back_probe, "bin/align-back-actions")
    align_left_right_probe = "align-left-right" if mode == "official" else "align-left-right-seeded"
    if align_left_right_probe not in v or f"{v[align_left_right_probe]}/bin/align-left-right-actions" not in checksums:
        raise SystemExit(f"pinned oracle image is missing a verified {align_left_right_probe} observer")
    env["ARES_ORCA_ALIGN_LEFT_RIGHT_BIN"] = vpath(align_left_right_probe, "bin/align-left-right-actions")
    align_center_probe = "align-center" if mode == "official" else "align-center-seeded"
    if align_center_probe not in v or f"{v[align_center_probe]}/bin/align-center-actions" not in checksums:
        raise SystemExit(f"pinned oracle image is missing a verified {align_center_probe} observer")
    env["ARES_ORCA_ALIGN_CENTER_BIN"] = vpath(align_center_probe, "bin/align-center-actions")
    distribute_probe = "distribute" if mode == "official" else "distribute-seeded"
    if distribute_probe not in v or f"{v[distribute_probe]}/bin/distribute-actions" not in checksums:
        raise SystemExit(f"pinned oracle image is missing a verified {distribute_probe} observer")
    env["ARES_ORCA_DISTRIBUTE_BIN"] = vpath(distribute_probe, "bin/distribute-actions")
    align_z_probe = "align-z" if mode == "official" else "align-z-seeded"
    if align_z_probe not in v or f"{v[align_z_probe]}/bin/align-z-actions" not in checksums:
        raise SystemExit(f"pinned oracle image is missing a verified {align_z_probe} observer")
    env["ARES_ORCA_ALIGN_Z_BIN"] = vpath(align_z_probe, "bin/align-z-actions")
    align_cross_plate_probe = "align-cross-plate" if mode == "official" else "align-cross-plate-seeded"
    if align_cross_plate_probe not in v or f"{v[align_cross_plate_probe]}/bin/align-cross-plate-actions" not in checksums:
        raise SystemExit(f"pinned oracle image is missing a verified {align_cross_plate_probe} observer")
    env["ARES_ORCA_ALIGN_CROSS_PLATE_BIN"] = vpath(align_cross_plate_probe, "bin/align-cross-plate-actions")
    align_centerz_distributez_probe = "align-centerz-distributez" if mode == "official" else "align-centerz-distributez-seeded"
    if align_centerz_distributez_probe not in v or f"{v[align_centerz_distributez_probe]}/bin/align-centerz-distributez-actions" not in checksums:
        raise SystemExit(f"pinned oracle image is missing a verified {align_centerz_distributez_probe} observer")
    env["ARES_ORCA_ALIGN_CENTERZ_DISTRIBUTEZ_BIN"] = vpath(align_centerz_distributez_probe, "bin/align-centerz-distributez-actions")
    align_to_plate_probe = "align-to-plate" if mode == "official" else "align-to-plate-seeded"
    if align_to_plate_probe not in v or f"{v[align_to_plate_probe]}/bin/align-to-plate-actions" not in checksums:
        raise SystemExit(f"pinned oracle image is missing a verified {align_to_plate_probe} observer")
    env["ARES_ORCA_ALIGN_TO_PLATE_BIN"] = vpath(align_to_plate_probe, "bin/align-to-plate-actions")
    preset_probe = "preset-select"
    if preset_probe not in v or f"{v[preset_probe]}/bin/orca-slicer" not in checksums:
        raise SystemExit("pinned oracle image is missing a verified preset-select observer")
    env["ARES_REQUIRE_ORCA"] = "1"
    env["ARES_ORCA_PRESET_SELECT_BIN"] = vpath(preset_probe, "bin/orca-slicer")
    env["ARES_ORCA_FILAMENT_REFRESH_BIN"] = vpath(preset_probe, "bin/orca-slicer")
    thumbnail_probe = "gcode-thumbnails"
    if thumbnail_probe not in v or f"{v[thumbnail_probe]}/bin/gcode-thumbnail-observer" not in checksums:
        raise SystemExit("pinned oracle image is missing a verified gcode-thumbnails observer")
    env["ARES_GCODE_THUMBNAILS_BIN"] = vpath(thumbnail_probe, "bin/gcode-thumbnail-observer")
    calibration_probe = "calibration"
    if calibration_probe not in v or f"{v[calibration_probe]}/bin/calibration-probe" not in checksums:
        raise SystemExit("pinned oracle image is missing a verified calibration observer")
    env["ARES_CALIBRATION_BIN"] = vpath(calibration_probe, "bin/calibration-probe")
    env["ARES_GDB_BIN"] = vpath("gdb", "bin/gdb")
    env["ARES_PREHEAT_MOVE_DURATIONS_BIN"] = vpath("preheat-move-durations", "bin/orca-slicer")

if mode == "official":
    env["ARES_PARITY_LANE"] = "official"
    env["ARES_ORCA_BIN"] = f"{repo}/scripts/orca-parity.sh"
    if appdir:
        env["ORCA_APPDIR"] = appdir
        env["ORCA_JOB_APPDIR"] = job_appdir or f"{appdir}-job"
        env["ARES_ORCA_NATIVE_BIN"] = f"{appdir}/bin/orca-slicer"
        env["ARES_ORCA_REFERENCE_BINARY"] = f"{appdir}/bin/orca-slicer"
        env["ARES_ORCA_RESOURCES_DIR"] = f"{appdir}/resources"
elif mode == "seeded":
    env["ARES_PARITY_LANE"] = "seeded"
    env["ARES_PARITY_SEEDED_REFERENCE"] = "1"
    env["ARES_ORCA_BIN"] = f"{repo}/scripts/orca-seeded-parity.sh"
    env["ARES_ORCA_NATIVE_BIN"] = vpath("seed-replay", "bin/.orca-slicer-wrapped")
    env["ARES_ORCA_REFERENCE_BINARY"] = vpath("seed-replay", "bin/.orca-slicer-wrapped")
    env["ARES_ORCA_RESOURCES_DIR"] = vpath("seed-replay", "share/OrcaSlicer")
elif mode == "web":
    env["ARES_REQUIRE_ORCA"] = "1"
    env["ARES_ORCA_BIN"] = f"{repo}/scripts/orca-parity.sh"
    env["ARES_SEGMENT_COLOR_BIN"] = vpath("segment-colors", "bin/orca-slicer")
    env["ARES_ORCA_PRESET_SELECT_BIN"] = vpath("preset-select", "bin/orca-slicer")
    env["ARES_ORCA_FILAMENT_REFRESH_BIN"] = vpath("preset-select", "bin/orca-slicer")
    if appdir:
        env["ORCA_APPDIR"] = appdir
        env["ORCA_JOB_APPDIR"] = job_appdir or f"{appdir}-job"
        env["ARES_ORCA_NATIVE_BIN"] = f"{appdir}/bin/orca-slicer"
        env["ARES_ORCA_REFERENCE_BINARY"] = f"{appdir}/bin/orca-slicer"
        env["ARES_ORCA_RESOURCES_DIR"] = f"{appdir}/resources"

if mode == "web" and ("calibration" not in v or "split" not in v or "split-seeded" not in v or "center" not in v or "center-seeded" not in v or "drop" not in v or "drop-seeded" not in v or "center-multi" not in v or "center-multi-seeded" not in v or "align-front" not in v or "align-front-seeded" not in v or "align-back" not in v or "align-back-seeded" not in v or "align-left-right" not in v or "align-left-right-seeded" not in v or "align-center" not in v or "align-center-seeded" not in v or "distribute" not in v or "distribute-seeded" not in v or "align-z" not in v or "align-z-seeded" not in v or "extruder-clip" not in v or "extruder-clip-seeded" not in v or "align-cross-plate" not in v or "align-cross-plate-seeded" not in v or "align-centerz-distributez" not in v or "align-centerz-distributez-seeded" not in v or "align-to-plate" not in v or "align-to-plate-seeded" not in v or "printable-auto-drop" not in v or "printable-auto-drop-seeded" not in v or "clone-selection" not in v or "clone-selection-seeded" not in v or "export-stl" not in v or "export-stl-seeded" not in v or "export-3mf" not in v or "export-3mf-seeded" not in v):
    raise SystemExit("pinned oracle image is missing split, center, drop, center-multi, align-front, align-back, align-left-right, align-center, distribute, align-z or extruder-clip or align-cross-plate or align-centerz-distributez or align-to-plate or printable-auto-drop or clone-selection or export-stl or export-3mf or calibration observers")
if "split" in v and "split-seeded" in v:
    env["ARES_ORCA_SPLIT_OFFICIAL_BIN"] = vpath("split", "bin/split-actions")
    env["ARES_ORCA_SPLIT_SEEDED_BIN"] = vpath("split-seeded", "bin/split-actions")
if "center" in v and "center-seeded" in v:
    env["ARES_ORCA_CENTER_OFFICIAL_BIN"] = vpath("center", "bin/center-actions")
    env["ARES_ORCA_CENTER_SEEDED_BIN"] = vpath("center-seeded", "bin/center-actions")
if "drop" in v and "drop-seeded" in v:
    env["ARES_ORCA_DROP_OFFICIAL_BIN"] = vpath("drop", "bin/drop-actions")
    env["ARES_ORCA_DROP_SEEDED_BIN"] = vpath("drop-seeded", "bin/drop-actions")
if "printable-auto-drop" in v and "printable-auto-drop-seeded" in v:
    env["ARES_ORCA_PRINTABLE_AUTO_DROP_OFFICIAL_BIN"] = vpath("printable-auto-drop", "bin/printable-auto-drop-actions")
    env["ARES_ORCA_PRINTABLE_AUTO_DROP_SEEDED_BIN"] = vpath("printable-auto-drop-seeded", "bin/printable-auto-drop-actions")
if "clone-selection" in v and "clone-selection-seeded" in v:
    env["ARES_ORCA_CLONE_SELECTION_OFFICIAL_BIN"] = vpath("clone-selection", "bin/clone-selection-actions")
    env["ARES_ORCA_CLONE_SELECTION_SEEDED_BIN"] = vpath("clone-selection-seeded", "bin/clone-selection-actions")
if "export-stl" in v and "export-stl-seeded" in v:
    env["ARES_ORCA_EXPORT_STL_OFFICIAL_BIN"] = vpath("export-stl", "bin/export-stl-actions")
    env["ARES_ORCA_EXPORT_STL_SEEDED_BIN"] = vpath("export-stl-seeded", "bin/export-stl-actions")
if "export-3mf" in v and "export-3mf-seeded" in v:
    env["ARES_ORCA_EXPORT_3MF_OFFICIAL_BIN"] = vpath("export-3mf", "bin/export-3mf-actions")
    env["ARES_ORCA_EXPORT_3MF_SEEDED_BIN"] = vpath("export-3mf-seeded", "bin/export-3mf-actions")
if "center-multi" in v and "center-multi-seeded" in v:
    env["ARES_ORCA_CENTER_MULTI_OFFICIAL_BIN"] = vpath("center-multi", "bin/center-multi-actions")
    env["ARES_ORCA_CENTER_MULTI_SEEDED_BIN"] = vpath("center-multi-seeded", "bin/center-multi-actions")
if "align-front" in v and "align-front-seeded" in v:
    env["ARES_ORCA_ALIGN_FRONT_OFFICIAL_BIN"] = vpath("align-front", "bin/align-front-actions")
    env["ARES_ORCA_ALIGN_FRONT_SEEDED_BIN"] = vpath("align-front-seeded", "bin/align-front-actions")
if "align-back" in v and "align-back-seeded" in v:
    env["ARES_ORCA_ALIGN_BACK_OFFICIAL_BIN"] = vpath("align-back", "bin/align-back-actions")
    env["ARES_ORCA_ALIGN_BACK_SEEDED_BIN"] = vpath("align-back-seeded", "bin/align-back-actions")
if "align-left-right" in v and "align-left-right-seeded" in v:
    env["ARES_ORCA_ALIGN_LEFT_RIGHT_OFFICIAL_BIN"] = vpath("align-left-right", "bin/align-left-right-actions")
    env["ARES_ORCA_ALIGN_LEFT_RIGHT_SEEDED_BIN"] = vpath("align-left-right-seeded", "bin/align-left-right-actions")
if "align-center" in v and "align-center-seeded" in v:
    env["ARES_ORCA_ALIGN_CENTER_OFFICIAL_BIN"] = vpath("align-center", "bin/align-center-actions")
    env["ARES_ORCA_ALIGN_CENTER_SEEDED_BIN"] = vpath("align-center-seeded", "bin/align-center-actions")
if "distribute" in v and "distribute-seeded" in v:
    env["ARES_ORCA_DISTRIBUTE_OFFICIAL_BIN"] = vpath("distribute", "bin/distribute-actions")
    env["ARES_ORCA_DISTRIBUTE_SEEDED_BIN"] = vpath("distribute-seeded", "bin/distribute-actions")
if "align-z" in v and "align-z-seeded" in v:
    env["ARES_ORCA_ALIGN_Z_OFFICIAL_BIN"] = vpath("align-z", "bin/align-z-actions")
    env["ARES_ORCA_ALIGN_Z_SEEDED_BIN"] = vpath("align-z-seeded", "bin/align-z-actions")
if "align-cross-plate" in v and "align-cross-plate-seeded" in v:
    env["ARES_ORCA_ALIGN_CROSS_PLATE_OFFICIAL_BIN"] = vpath("align-cross-plate", "bin/align-cross-plate-actions")
    env["ARES_ORCA_ALIGN_CROSS_PLATE_SEEDED_BIN"] = vpath("align-cross-plate-seeded", "bin/align-cross-plate-actions")
if "align-centerz-distributez" in v and "align-centerz-distributez-seeded" in v:
    env["ARES_ORCA_ALIGN_CENTERZ_DISTRIBUTEZ_OFFICIAL_BIN"] = vpath("align-centerz-distributez", "bin/align-centerz-distributez-actions")
    env["ARES_ORCA_ALIGN_CENTERZ_DISTRIBUTEZ_SEEDED_BIN"] = vpath("align-centerz-distributez-seeded", "bin/align-centerz-distributez-actions")
if "extruder-clip" in v and "extruder-clip-seeded" in v:
    env["ARES_ORCA_EXTRUDER_CLIP_OFFICIAL_BIN"] = vpath("extruder-clip", "bin/extruder-clip-actions")
    env["ARES_ORCA_EXTRUDER_CLIP_SEEDED_BIN"] = vpath("extruder-clip-seeded", "bin/extruder-clip-actions")
if "align-to-plate" in v and "align-to-plate-seeded" in v:
    env["ARES_ORCA_ALIGN_TO_PLATE_OFFICIAL_BIN"] = vpath("align-to-plate", "bin/align-to-plate-actions")
    env["ARES_ORCA_ALIGN_TO_PLATE_SEEDED_BIN"] = vpath("align-to-plate-seeded", "bin/align-to-plate-actions")

for k, val in sorted(env.items()):
    print(f"{k}={val}")
PYEOF
