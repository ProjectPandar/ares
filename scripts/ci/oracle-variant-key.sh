#!/usr/bin/env bash
set -euo pipefail

variant="${1:-}"
case "$variant" in
  merged-oracle|seed-replay|plate-custom-gcodes|preheat-move-durations|segment-colors|preset-select|three-mf-import|triangle-paint|cut-groove|split|split-seeded|center|center-seeded|drop|drop-seeded|center-multi|center-multi-seeded|align-front|align-front-seeded|align-back|align-back-seeded|align-left-right|align-left-right-seeded|align-center|align-center-seeded|distribute|distribute-seeded|align-z|align-z-seeded|extruder-clip|extruder-clip-seeded|align-cross-plate|align-cross-plate-seeded|align-centerz-distributez|align-centerz-distributez-seeded|align-to-plate|align-to-plate-seeded|printable-auto-drop|printable-auto-drop-seeded|clone-selection|clone-selection-seeded|brim-ears|gcode-thumbnails|config-rules|measure-probe|toolpaths-obj|export-stl|export-stl-seeded|export-3mf|export-3mf-seeded) ;;
  *) printf 'unknown oracle variant: %s\n' "$variant" >&2; exit 2 ;;
esac

cd "$(dirname "$0")/../.."
# shellcheck source=scripts/ci/oracle-image.env
source scripts/ci/oracle-image.env

fingerprint="$(
  {
    printf 'ORCA_REF=%s\nORCA_NIXPKGS_REV=%s\n' "$ORCA_REF" "$ORCA_NIXPKGS_REV"
    {
      printf '%s\0' scripts/ci/build-oracle.sh
      git ls-files -z -- tools/chain-probe/
    } | LC_ALL=C sort -z | xargs -0 sha256sum --
  } | sha256sum
)"
printf 'oracle-variant-%s-%s\n' "$variant" "${fingerprint%% *}"
