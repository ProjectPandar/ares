#!/usr/bin/env bash
# Builds one pinned OrcaSlicer v2.5.5 (3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a)
# program of scripts/ci/oracles.tsv or a runtime dependency for CI and prints the
# resulting /nix/store path(s) on stdout.
# build-oracle.sh --list prints every variant of the table, build-oracle.sh --key
# <variant> the derivation it would build, build-oracle.sh --out <variant> the
# store path that derivation yields.
set -euo pipefail

usage="usage: build-oracle.sh --list | [--key | --out] <variant>"
repo="$(cd "$(dirname "$0")/../.." && pwd)"
table="$repo/scripts/ci/oracles.tsv"

if [ "${1:-}" = "--list" ]; then
  awk '!/^#/ && NF { print $1; if ($2 == "two") print $1 "-seeded" }' "$table"
  exit
fi
attribute=""
case "${1:-}" in
  --key) attribute=drvPath; shift ;;
  --out) attribute=outPath; shift ;;
esac
variant="${1:?$usage}"

case "$variant" in
  gdb|patchelf|glibcLocales|official-libs) ;;
  *)
    if ! bash "$0" --list | grep -Fqx -- "$variant"; then
      echo "unknown oracle variant: $variant" >&2
      exit 2
    fi
    ;;
esac

jobs_flag=(--cores "${ORCA_BUILD_CORES:-4}" --max-jobs 1)
if [ "${ORACLE_SUBSTITUTE_ONLY:-0}" = "1" ]; then
  jobs_flag=(--max-jobs 0)
fi

# Pinned nixpkgs commit matching the release oracle toolchain
# (narHash sha256-dveqXShac4ZH9whSBeFyP8GY4iQU6zpMIkyCgPUdLOY=).
NIXPKGS_URL="github:NixOS/nixpkgs/dc56dcbed57fa354b45a3a68a4eedd74663ae5ce"
nixpkgs="${ORCA_PROCGCODE_NIXPKGS:-$(nix eval --raw --expr "(builtins.getFlake \"$NIXPKGS_URL\").outPath")}"

case "$variant" in
  gdb|patchelf|glibcLocales)
    exec nix build "${jobs_flag[@]}" --no-link --print-out-paths "$NIXPKGS_URL#$variant"
    ;;
  official-libs)
    NIX_PATH="nixpkgs=$nixpkgs" \
      exec nix build --impure "${jobs_flag[@]}" --no-link --print-out-paths --expr \
      'with import <nixpkgs> {}; builtins.map lib.getLib [ gtk3 webkitgtk_4_1 libGLU pango glib glib-networking gst_all_1.gstreamer gst_all_1.gst-plugins-base libsoup_3 libx11 libxext libxkbcommon libSM libICE libglvnd stdenv.cc.cc.lib wayland harfbuzz atk cairo gdk-pixbuf fontconfig.lib dbus libsecret glibc ]'
    ;;
esac

recipe="${variant%-seeded}"
export ORCA_PROCGCODE_NIXPKGS="$nixpkgs"
if [ "$recipe" = "calibration" ]; then
  export ORCA_CALIBRATION_BASE_RECIPE="$repo/tools/chain-probe/merged-oracle.nix"
fi
if [ "$variant" != "$recipe" ]; then
  export "ORCA_$(tr 'a-z-' 'A-Z_' <<<"$recipe")_SEEDED=1" ORCA_REPLAY_SEED=0
fi
recipe="$repo/tools/chain-probe/$recipe.nix"
if [ -n "$attribute" ]; then
  exec nix eval --impure --raw --file "$recipe" "$attribute"
fi
exec nix build --impure "${jobs_flag[@]}" --no-link --print-out-paths --file "$recipe"
