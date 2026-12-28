#!/usr/bin/env bash
# Build the config-rules probe from the real OrcaSlicer 2.5.0 GUI sources:
#   - src/slic3r/GUI/ConfigManipulation.cpp (unmodified)
#   - the Tab::on_value_change span 2400-2480 of src/slic3r/GUI/Tab.cpp, cut out
#     mechanically by the markers below (no hand editing)
#   - libslic3r Config/PrintConfig/MaterialType/AdaptivePA sources
#
# Usage: ORCA_SRC=/path/to/orca-source tools/config-rules-probe/build.sh [output-dir]
# The default output-dir is target/config-rules-probe; the binary is config-probe.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
SRC="${ORCA_SRC:-$ROOT/OrcaSlicer}"
DEPS="${ORCA_DEPS:-$SRC/deps/build/OrcaSlicer_dep/usr/local}"
OUT="${1:-$ROOT/target/config-rules-probe}"
OBJ="$OUT/obj"
GEN="$OUT/gen"
STUBS="$ROOT/tools/config-rules-probe/stubs"
mkdir -p "$OBJ" "$GEN"

if [[ ! -f "$SRC/src/slic3r/GUI/ConfigManipulation.cpp" || ! -f "$SRC/src/slic3r/GUI/Tab.cpp" ]]; then
  echo "missing OrcaSlicer 2.5.0 source tree at $SRC (set ORCA_SRC)" >&2
  exit 1
fi
if [[ ! -d "$DEPS/lib" || ! -d "$DEPS/include" ]]; then
  echo "missing OrcaSlicer dependencies at $DEPS (set ORCA_DEPS)" >&2
  exit 1
fi

cat > "$GEN/libslic3r_version.h" <<'VER'
#ifndef __SLIC3R_VERSION_H
#define __SLIC3R_VERSION_H
#define SLIC3R_APP_NAME "OrcaSlicer"
#define SLIC3R_APP_KEY "OrcaSlicer"
#define SLIC3R_VERSION "2.5.0"
#define SoftFever_VERSION "2.5.0-beta"
#define SLIC3R_BUILD_ID ""
#define BBL_INTERNAL_TESTING FALSE
#define ORCA_CHECK_GCODE_PLACEHOLDERS 0
#endif
VER

# Cut the exact Tab.cpp span for support_type/support_filament/support_interface_filament/
# make_overhang_printable from the pinned source, without editing the text.
awk '
  /\/\/ BBS set support style to default when support type changes/ {on=1}
  on {print}
  on && /if \(opt_key == "sparse_infill_rotate_template"\) \{/ {exit}
' "$SRC/src/slic3r/GUI/Tab.cpp" > "$GEN/tab_change_span.raw"
if [[ ! -s "$GEN/tab_change_span.raw" ]]; then
  echo "could not locate Tab.cpp marker span" >&2
  exit 1
fi
# Drop the trailing sparse_infill_rotate_template guard line and following blank if present.
awk '/if \(opt_key == "sparse_infill_rotate_template"\) \{/{exit} {print}' "$GEN/tab_change_span.raw" > "$GEN/tab_change_span.inc"
rm -f "$GEN/tab_change_span.raw"

NJ="$(dirname "$(dirname "$(find "$SRC" -path '*nlohmann/json.hpp' -print -quit)")")"
INC=(
  -I"$STUBS"
  -I"$GEN"
  -I"$SRC/src"
  -I"$SRC/src/slic3r/GUI"
  -I"$DEPS/include"
  -I"$DEPS/include/eigen3"
  -I"$SRC/src/libslic3r"
  -I"$SRC/deps_src"
  -I"$SRC/deps_src/semver"
  -I"$NJ"
)
CXXFLAGS=(-std=c++17 -O0 -g -ffunction-sections -fdata-sections -w)
PIDS=()

compile() {
  local src="$1" obj="$2"; shift 2
  echo "CXX $(basename "$obj")" >&2
  g++ "${CXXFLAGS[@]}" -c "$src" -o "$obj" "${INC[@]}" "$@" &
  PIDS+=($!)
}

# Compile through a build-dir symlink so quoted includes such as "I18N.hpp" resolve
# to the stub directory before the GUI source directory next to the real file.
ln -sf "$SRC/src/slic3r/GUI/ConfigManipulation.cpp" "$GEN/ConfigManipulation.cpp"
compile "$GEN/ConfigManipulation.cpp" "$OBJ/ConfigManipulation.o" -O2
compile "$ROOT/tools/config-rules-probe/probe.cpp" "$OBJ/probe.o" -O2
compile "$ROOT/tools/config-rules-probe/probe_stubs.cpp" "$OBJ/probe_stubs.o"
compile "$SRC/src/libslic3r/Config.cpp" "$OBJ/Config.o"
compile "$SRC/src/libslic3r/PrintConfig.cpp" "$OBJ/PrintConfig.o"
compile "$SRC/src/libslic3r/MaterialType.cpp" "$OBJ/MaterialType.o"
compile "$SRC/src/libslic3r/GCode/AdaptivePAProcessor.cpp" "$OBJ/AdaptivePAProcessor.o" \
  -I"$SRC/deps_src/libigl" -I"$DEPS/include/occt"
compile "$SRC/src/libslic3r/GCode/AdaptivePAInterpolator.cpp" "$OBJ/AdaptivePAInterpolator.o"
compile "$SRC/src/libslic3r/GCode/PchipInterpolatorHelper.cpp" "$OBJ/PchipInterpolatorHelper.o"
status=0
for pid in "${PIDS[@]}"; do wait "$pid" || status=1; done
if [[ "$status" -ne 0 ]]; then
  echo "compile failed" >&2
  exit 1
fi

echo "LINK config-probe" >&2
g++ -std=c++17 -O0 -g -Wl,--gc-sections \
  "$OBJ"/*.o \
  -L"$DEPS/lib" \
  -Wl,--start-group \
  -lboost_log -lboost_log_setup -lboost_thread -lboost_filesystem -lboost_nowide \
  -lboost_chrono -lboost_atomic -lboost_date_time \
  -Wl,--end-group -lpthread -ldl \
  -o "$OUT/config-probe"
echo "built $OUT/config-probe" >&2
