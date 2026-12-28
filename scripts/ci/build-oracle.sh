#!/usr/bin/env bash
# Builds one pinned OrcaSlicer v2.5.5 (3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a)
# oracle variant or runtime dependency for CI and prints the resulting /nix/store
# path(s) on stdout.
set -euo pipefail

variant="${1:?usage: build-oracle.sh <variant>}"
repo="$(cd "$(dirname "$0")/../.." && pwd)"

jobs_flag=(--cores "${ORCA_BUILD_CORES:-4}" --max-jobs 1)
if [ "${ORACLE_SUBSTITUTE_ONLY:-0}" = "1" ]; then
  jobs_flag=(--max-jobs 0)
fi

# Pinned nixpkgs commit matching the release oracle toolchain
# (narHash sha256-dveqXShac4ZH9whSBeFyP8GY4iQU6zpMIkyCgPUdLOY=).
NIXPKGS_URL="github:NixOS/nixpkgs/dc56dcbed57fa354b45a3a68a4eedd74663ae5ce"
nixpkgs="${ORCA_PROCGCODE_NIXPKGS:-$(nix eval --raw --expr "(builtins.getFlake \"$NIXPKGS_URL\").outPath")}"

case "$variant" in
  merged-oracle|seed-replay|plate-custom-gcodes|preheat-move-durations|segment-colors|preset-select|three-mf-import|triangle-paint|cut-groove|split|split-seeded|center|center-seeded|drop|drop-seeded|center-multi|center-multi-seeded|align-front|align-front-seeded|align-back|align-back-seeded|align-left-right|align-left-right-seeded|align-center|align-center-seeded|distribute|distribute-seeded|align-z|align-z-seeded|extruder-clip|extruder-clip-seeded|align-cross-plate|align-cross-plate-seeded|align-centerz-distributez|align-centerz-distributez-seeded|align-to-plate|align-to-plate-seeded|printable-auto-drop|printable-auto-drop-seeded|clone-selection|clone-selection-seeded|brim-ears|gcode-thumbnails|config-rules|calibration|measure-probe|export-stl|export-stl-seeded|export-3mf|export-3mf-seeded)
    if [ "$variant" = "gcode-thumbnails" ]; then
      ORCA_THUMBNAILS_BASE_RECIPE="$repo/tools/chain-probe/merged-oracle.nix" ORCA_PROCGCODE_NIXPKGS="$nixpkgs" \
        exec nix build --impure "${jobs_flag[@]}" --no-link --print-out-paths \
        --file "$repo/tools/chain-probe/gcode-thumbnails.nix"
    fi
    if [ "$variant" = "calibration" ]; then
      ORCA_CALIBRATION_BASE_RECIPE="$repo/tools/chain-probe/merged-oracle.nix" ORCA_PROCGCODE_NIXPKGS="$nixpkgs" \
        exec nix build --impure "${jobs_flag[@]}" --no-link --print-out-paths \
        --file "$repo/tools/chain-probe/calibration.nix"
    fi
    if [ "$variant" = "distribute-seeded" ]; then
      ORCA_DISTRIBUTE_SEEDED=1 ORCA_REPLAY_SEED=0 ORCA_PROCGCODE_NIXPKGS="$nixpkgs" \
        exec nix build --impure "${jobs_flag[@]}" --no-link --print-out-paths \
        --file "$repo/tools/chain-probe/distribute.nix"
    fi
    if [ "$variant" = "extruder-clip-seeded" ]; then
      ORCA_EXTRUDER_CLIP_SEEDED=1 ORCA_REPLAY_SEED=0 ORCA_PROCGCODE_NIXPKGS="$nixpkgs" \
        exec nix build --impure "${jobs_flag[@]}" --no-link --print-out-paths \
        --file "$repo/tools/chain-probe/extruder-clip.nix"
    fi
    if [ "$variant" = "align-z-seeded" ]; then
      ORCA_ALIGN_Z_SEEDED=1 ORCA_REPLAY_SEED=0 ORCA_PROCGCODE_NIXPKGS="$nixpkgs" \
        exec nix build --impure "${jobs_flag[@]}" --no-link --print-out-paths \
        --file "$repo/tools/chain-probe/align-z.nix"
    fi
    if [ "$variant" = "align-to-plate-seeded" ]; then
      ORCA_ALIGN_TO_PLATE_SEEDED=1 ORCA_REPLAY_SEED=0 ORCA_PROCGCODE_NIXPKGS="$nixpkgs" \
        exec nix build --impure "${jobs_flag[@]}" --no-link --print-out-paths \
        --file "$repo/tools/chain-probe/align-to-plate.nix"
    fi
    if [ "$variant" = "align-centerz-distributez-seeded" ]; then
      ORCA_ALIGN_CENTERZ_DISTRIBUTEZ_SEEDED=1 ORCA_REPLAY_SEED=0 ORCA_PROCGCODE_NIXPKGS="$nixpkgs" \
        exec nix build --impure "${jobs_flag[@]}" --no-link --print-out-paths \
        --file "$repo/tools/chain-probe/align-centerz-distributez.nix"
    fi
    if [ "$variant" = "align-cross-plate-seeded" ]; then
      ORCA_ALIGN_CROSS_PLATE_SEEDED=1 ORCA_REPLAY_SEED=0 ORCA_PROCGCODE_NIXPKGS="$nixpkgs" \
        exec nix build --impure "${jobs_flag[@]}" --no-link --print-out-paths \
        --file "$repo/tools/chain-probe/align-cross-plate.nix"
    fi
    if [ "$variant" = "align-center-seeded" ]; then
      ORCA_ALIGN_CENTER_SEEDED=1 ORCA_REPLAY_SEED=0 ORCA_PROCGCODE_NIXPKGS="$nixpkgs" \
        exec nix build --impure "${jobs_flag[@]}" --no-link --print-out-paths \
        --file "$repo/tools/chain-probe/align-center.nix"
    fi
    if [ "$variant" = "align-left-right-seeded" ]; then
      ORCA_ALIGN_LEFT_RIGHT_SEEDED=1 ORCA_REPLAY_SEED=0 ORCA_PROCGCODE_NIXPKGS="$nixpkgs" \
        exec nix build --impure "${jobs_flag[@]}" --no-link --print-out-paths \
        --file "$repo/tools/chain-probe/align-left-right.nix"
    fi
    if [ "$variant" = "align-back-seeded" ]; then
      ORCA_ALIGN_BACK_SEEDED=1 ORCA_REPLAY_SEED=0 ORCA_PROCGCODE_NIXPKGS="$nixpkgs" \
        exec nix build --impure "${jobs_flag[@]}" --no-link --print-out-paths \
        --file "$repo/tools/chain-probe/align-back.nix"
    fi
    if [ "$variant" = "align-front-seeded" ]; then
      ORCA_ALIGN_FRONT_SEEDED=1 ORCA_REPLAY_SEED=0 ORCA_PROCGCODE_NIXPKGS="$nixpkgs" \
        exec nix build --impure "${jobs_flag[@]}" --no-link --print-out-paths \
        --file "$repo/tools/chain-probe/align-front.nix"
    fi
    if [ "$variant" = "center-multi-seeded" ]; then
      ORCA_CENTER_MULTI_SEEDED=1 ORCA_REPLAY_SEED=0 ORCA_PROCGCODE_NIXPKGS="$nixpkgs" \
        exec nix build --impure "${jobs_flag[@]}" --no-link --print-out-paths \
        --file "$repo/tools/chain-probe/center-multi.nix"
    fi
    if [ "$variant" = "clone-selection-seeded" ]; then
      ORCA_CLONE_SELECTION_SEEDED=1 ORCA_REPLAY_SEED=0 ORCA_PROCGCODE_NIXPKGS="$nixpkgs" \
        exec nix build --impure "${jobs_flag[@]}" --no-link --print-out-paths \
        --file "$repo/tools/chain-probe/clone-selection.nix"
    fi
    if [ "$variant" = "export-stl-seeded" ]; then
      ORCA_EXPORT_STL_SEEDED=1 ORCA_REPLAY_SEED=0 ORCA_PROCGCODE_NIXPKGS="$nixpkgs" \
        exec nix build --impure "${jobs_flag[@]}" --no-link --print-out-paths \
        --file "$repo/tools/chain-probe/export-stl.nix"
    fi
    if [ "$variant" = "export-3mf-seeded" ]; then
      ORCA_EXPORT_3MF_SEEDED=1 ORCA_REPLAY_SEED=0 ORCA_PROCGCODE_NIXPKGS="$nixpkgs" \
        exec nix build --impure "${jobs_flag[@]}" --no-link --print-out-paths \
        --file "$repo/tools/chain-probe/export-3mf.nix"
    fi
    if [ "$variant" = "printable-auto-drop-seeded" ]; then
      ORCA_PRINTABLE_AUTO_DROP_SEEDED=1 ORCA_REPLAY_SEED=0 ORCA_PROCGCODE_NIXPKGS="$nixpkgs" \
        exec nix build --impure "${jobs_flag[@]}" --no-link --print-out-paths \
        --file "$repo/tools/chain-probe/printable-auto-drop.nix"
    fi
    if [ "$variant" = "drop-seeded" ]; then
      ORCA_DROP_SEEDED=1 ORCA_REPLAY_SEED=0 ORCA_PROCGCODE_NIXPKGS="$nixpkgs" \
        exec nix build --impure "${jobs_flag[@]}" --no-link --print-out-paths \
        --file "$repo/tools/chain-probe/drop.nix"
    fi
    if [ "$variant" = "center-seeded" ]; then
      ORCA_CENTER_SEEDED=1 ORCA_REPLAY_SEED=0 ORCA_PROCGCODE_NIXPKGS="$nixpkgs" \
        exec nix build --impure "${jobs_flag[@]}" --no-link --print-out-paths \
        --file "$repo/tools/chain-probe/center.nix"
    fi
    if [ "$variant" = "split-seeded" ]; then
      ORCA_SPLIT_SEEDED=1 ORCA_REPLAY_SEED=0 ORCA_PROCGCODE_NIXPKGS="$nixpkgs" \
        exec nix build --impure "${jobs_flag[@]}" --no-link --print-out-paths \
        --file "$repo/tools/chain-probe/split.nix"
    fi
    ORCA_PROCGCODE_NIXPKGS="$nixpkgs" \
      exec nix build --impure "${jobs_flag[@]}" --no-link --print-out-paths \
      --file "$repo/tools/chain-probe/$variant.nix"
    ;;
  gdb|patchelf|glibcLocales)
    exec nix build "${jobs_flag[@]}" --no-link --print-out-paths "$NIXPKGS_URL#$variant"
    ;;
  official-libs)
    NIX_PATH="nixpkgs=$nixpkgs" \
      exec nix build --impure "${jobs_flag[@]}" --no-link --print-out-paths --expr \
      'with import <nixpkgs> {}; builtins.map lib.getLib [ gtk3 webkitgtk_4_1 libGLU pango glib glib-networking gst_all_1.gstreamer gst_all_1.gst-plugins-base libsoup_3 libx11 libxext libxkbcommon libSM libICE libglvnd stdenv.cc.cc.lib wayland harfbuzz atk cairo gdk-pixbuf fontconfig.lib dbus libsecret glibc ]'
    ;;
  *)
    echo "unknown oracle variant: $variant" >&2
    exit 2
    ;;
esac
