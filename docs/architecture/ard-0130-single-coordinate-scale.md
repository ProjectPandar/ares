# ARD-0130: Single coordinate scale (1e-6/mm)

Status: accepted (2026-12-25).

## Upstream boundary

- `src/libslic3r/libslic3r.h:43-48` defines `coord_t` as `int64_t` (the
  `int32_t` variant is disabled), so the normal `1e-6` lattice spans a range
  far beyond any physical bed; the original 32-bit interval limit no longer
  applies; `EPSILON = 1e-4` is at `:57`.
- `src/libslic3r/libslic3r.h:65-67` defines
  `SCALING_FACTOR_INTERNAL = 0.000001`,
  `SCALING_FACTOR_INTERNAL_LARGE_PRINTER = 0.00001`, and
  `LARGE_BED_THRESHOLD = 2147`; `:80` declares the mutable
  `extern double SCALING_FACTOR`. `:87-95,109` derive
  `SCALED_RESOLUTION`, `SCALED_SPARSE_INFILL_RESOLUTION`,
  `SCALED_SUPPORT_RESOLUTION`, `scale_`/`unscale_` and `SCALED_EPSILON` from
  that global.
- `src/libslic3r/libslic3r.cpp:3` initializes
  `double SCALING_FACTOR = SCALING_FACTOR_INTERNAL;` (1e-6).
- The only runtime assignment is
  `src/slic3r/GUI/Plater.cpp:15005-15010` in
  `Plater::priv::set_bed_shape`: when the printable-area bounding box's
  largest side is `<= LARGE_BED_THRESHOLD` it assigns 1e-6, otherwise 1e-5.
- The CLI entry `src/OrcaSlicer.cpp` (`CLI::run`, including the
  `--printable-area` override) never constructs a `Plater` or calls
  `set_bed_shape`, so the Native CLI always runs at 1e-6 on beds above
  2147 mm. This was verified by comparing Native CLI `--slice 0` runs with a
  3000 mm and a 2100 mm `--printable-area`: the exported slicedata JSON is
  identical and its raw coordinates are on the 1e-6 integer lattice.

## Decision

Ares uses one coordinate scale everywhere: `1e-6` per millimetre (the
`libslic3r.h:65` `SCALING_FACTOR_INTERNAL` value, 100 units per
`SCALED_EPSILON` since `EPSILON = 1e-4`). This applies to the CLI, web/WASM
and desktop project paths alike; there is no bed-size-dependent scale switch.

- Remove `CoordinateScale::LargeBed`, `LARGE_BED_SCALE`,
  `LARGE_BED_THRESHOLD_MM` and `CoordinateScale::from_printable_area`.
- The six `from_printable_area` callers use `CoordinateScale::Normal`.
- The two Clipper/AABB epsilon matches (`100` or `10`) become the constant
  `100`; the AABB `BoundingBoxWrapper` inflation and `SCALED_EPSILON` sites
  are evaluated on the same `1e-6` lattice as the rest of the slice.
- Keep the `CoordinateScale` type and the existing `scale` parameters on
  function signatures for a separate mechanical cleanup; no signature sweep is
  part of this decision.
- Keep `CoordinateScale::checked_scale`/`checked_scale_rounded` overflow
  checks: a printable area or coordinate that cannot be represented in the
  single lattice still ends in the existing typed refusal rather than wrapping.

## Known difference

OrcaSlicer's desktop window still switches its global `SCALING_FACTOR` to
`1e-5` for a bed whose printable-area bounding box exceeds 2147 mm at
`Plater.cpp:15005-15010`. The desktop window therefore rounds those beds to a
10 nm lattice, while Ares (and the Native CLI) use the 1 nm `1e-6` lattice.
This is an accepted difference: the desktop switch is a GUI-only global, the
Native CLI is the reproducible comparison target, and the upstream comment at
`libslic3r.h:58-63` and todo at `:64` note the coarse scale was considered
for 32-bit coordinates / because 1e-5 was thought sufficient, while `coord_t`
is now 64-bit.

### Native x86 arrange bounding box at 2^31 units and above

The official OrcaSlicer 2.5.0 Linux x86-64 binary (built for plain x86-64
without SSE4.2) pins Eigen 5.0.1. Its
`Eigen/src/Core/arch/SSE/PacketMath.h:944-955`
`pcmp_lt(const Packet2l&, const Packet2l&)` emulates the 64-bit signed compare
from 32-bit `pcmp_lt`/`pcmp_eq` lanes and compares the low halves as signed
when the high halves are equal. At a bed side of 2^31 units (2147.483648 mm)
or more, a coordinate whose low 32 bits have the top bit set compares below a
coordinate below 2^31, so the plain min/max in
`src/libslic3r/BoundingBox.hpp:99-112` (`cwiseMin`/`cwiseMax`) swaps `min` and
`max`. This was reproduced with Eigen 5.0.1 built for plain x86-64
(`-march=x86-64`): 2148 mm succeeded and 2200/3000 mm failed; a build with a
correct 64-bit compare does not show it. The ARM build has a correct compare,
and the desktop window's 1e-5 scale keeps such beds out of this range.

Measured on the Native CLI (`rotated-two-cubes.3mf`, `--arrange 1
--printable-area 0x0,Wx0,WxH,0xH`):

1. From a bed side of 2^31 units (2147.483648 mm) or more,
   `update_selected_items_inflation` (`Arrange.cpp:163,192,221`) sees a
   negative bed size, so item inflation becomes 0 and the bed margin 2.84
   instead of 3.84 mm. This moves the arranged objects by up to about 1 mm:
   2148x2148 moves 0.71/0.71 mm, 3000x1900 0.93/0.57 mm, and 1700x4200
   0.57/0.93 mm.
2. With one shrunk side over the limit, `call_with_bed` (`Arrange.cpp:1279-1293`)
   gets a negative rectangle area and uses the circumscribed circle bed instead
   of the rectangle box.
3. With both shrunk sides over the limit, `width()` and `height()` are both
   negative, the rectangle area test still passes, and `to_nestbin`
   (`Arrange.cpp:1189-1191`) builds a reversed `Box`; `nfpInnerRectBed`
   (`geometry_traits_nfp.hpp:182-214`) rejects the fit, so nothing is arranged.
   Native exits 0 on `--slice 0` leaving objects at their saved places
   (result.json Success), and exits 235 on `--slice N` with `An error occurred
   when auto-arranging object(s).` and return_code -21.

Ares keeps the correct min/max and arranges normally with the true rectangle
box in all these cases; there is no typed refusal and no ARD-0123 row. The
whole-output arrange parity tests cover the below-limit beds 2147x2147 and
2147x1500; no arrange test is above the limit.

## Scope and removed legacy

Removed: the dynamic scale selection, not the `CoordinateScale` parameter type.
The Clipper wrappers' explicit `CoordinateScale::Normal` conversions, the
AABB 100-unit epsilon, the resolution-derived tolerances and all other
upstream scale-dependent sites now agree on 1e-6. No test in the tree
referenced the removed `LargeBed` variant or `from_printable_area` directly,
so no test was deleted with it. Native whole-output parity coverage for the
large-bed cases lives in
`crates/ares-cli/tests/orca_parity/runner/large_bed_scale/`.
