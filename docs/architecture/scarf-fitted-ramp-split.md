# Fitting-aware scarf ramp-end split

## Upstream boundary

This slice ports the fitted `Polyline3` operations used by `split_at_slope_end`
in the `ExtrusionLoopSloped` constructor in OrcaSlicer v2.5.0
(`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`). `LayerRegion.cpp:1101–1113`
fits the wall before emission. `GCode.cpp:8719–8735` constructs the scarf
loop and then applies the seam-gap clip. The ramp-end split in
`ExtrusionEntity.cpp:493–525,593–609` delegates to
`Polyline3::split_at_length` and `split_at_index` (`Polyline.cpp:766–790,
901–1013`). It does not refit the split paths.

The Rust destination is the private `split::path` called by
`crates/ares-core/src/project_slice/gcode_emit/motion/scarf.rs:107–122`,
with implementation in `scarf/split.rs`. The point-only split and its
unconditional clearing of fittings are the compatibility scaffold being
replaced. This supersedes the fit-invalidation statement in
[the straight-chord spec](scarf-exact-length-straight-chord.md) for fitted
ramp-end splits; its snap and short-stub rules still apply.

## Included behavior

- Keep Native's source-path length scan, scaled endpoint interpolation, and
  snap threshold `min(half a slope step, 1 mm)`. Evaluate the short-stub
  decision on the original points: retain the exact cut and skip the next
  vertex only where Native's epsilon and 3D chord test permits it. Keep the
  snap-to-vertex and ordinary length-split branches, including endpoint and
  existing-vertex cases from `Polyline3::split_at_length`.
- Split the fitting spans along with the points. Keep unchanged spans and
  clip a spanning arc at the affected source index, projecting the vertex in
  scaled coordinates and updating its angle and length. Follow Native's
  linear fallback when clipping an existing arc fails (`Circle.cpp:225–241`,
  `Polyline.cpp:948–1013`). Rebase span indices to each output path.
- In the short-stub branch, use the length split for the ramp and split the
  original fitted path at the vertex after the stub for the flat. Prepend
  the ramp's endpoint to that flat, adding a linear join when needed without
  losing the retained fits (`ExtrusionEntity.cpp:511–513`,
  `Polyline.cpp:792–850,1015–1044`). Preserve the existing path roles, flow,
  width, and height. Do not change the behavior of unfitted paths.
- Use the resulting points in existing slope subdivision. **The ramp remains
  G1-only**; clearing its fitting metadata after subdivision is intentional.
  The flat retains its usable fits for the existing G2/G3 emitter, matching
  Native's distinction between sloped and ordinary paths (`GCode.cpp:10057–10156`).

No change to general arc fitting, seam selection, seam trim, seam-gap clipping,
scarf flow or speed, other callers' polyline operations, the time estimate,
or M73 placement. Do not add a second fit, a fixture-specific correction,
or a new public slicing interface. The earlier M73 difference is downstream
of a different motion stream and must disappear through motion parity.

## Witness and controls

Use runtime Native vs the public Ares CLI slice with the canonical Official
and Seeded preset environments. Preserve input and full output receipts.

- **`fixed-scarf` — failing-first witness.** Reuse the unsliced
  `matrix-r4/inputs/fixed-scarf.3mf` from the paired diagnosis, SHA-256
  `a05ff3bd18367055b2505730422fdc00dc698fce8d95e22577e0a9e0fccf2155`.
  This is the 6 mm synthetic overhanging dome, X1 Carbon 0.4 mm,
  `0.20mm Standard @BBL X1C`, Bambu PLA Basic, Classic walls, fitted arcs,
  unconditional external scarf, 10 mm ramp, ten steps, 10% start height,
  10% seam gap, and **no stored layer profile**. The diagnostic trace shows
  equal pre-fit and trimmed point sequences. At the Z6 cap, Native projects
  source i31 to `(1685034, -613312)`, while Ares retains
  `(1691178, -615539)` in `1e-6 mm` units. Both cut at
  `(1762454, -349534)`. The Native flat reaches the projected successor at
  `X129.793 Y126` and emits `G3 X129.554 Y126.897`; Ares emits G1s there.
  Qualify that ramp and flat arc in the Native stream before asserting
  whole-file equality; do not assert private point indices in the CLI test.
- **`fixed-scarf-linear` — scarf without fitted arcs.** The same fixed
  input with only `enable_arc_fitting=disabled`. Require a real ramp with
  changing Z and a linear flat. This controls the unfitted split and common
  cut behavior.
- **`fixed-cap-ordinary-arcs` — fitted cap without scarf.** The same fixed
  input with only `seam_slope_type=none`, leaving arc fitting enabled.
  Require an outer-wall arc on the cap and no scarf ramp there. This controls
  ordinary arc emission outside the changed split.
- **`adaptive-scarf` — supplemental regression.** The paired
  `matrix-r2/inputs/adaptive-scarf.3mf`, SHA-256
  `3044ab39d048d5f631a599d92bdbf242374a31353fabc8d2ecf43b43c9492075`,
  differs from the fixed input only by its saved `PlaterSession` profile
  (adaptive quality 0.15). Verify the fitted split at its Z5.831504 cap;
  it is not a control expected to pass before the fix.

The two new control variants must qualify on the unchanged base after test
approval; if either fails, report it before treating it as a passing control.
Retain the existing adjacent cases
`scarf_ramp_keeps_exact_length_without_a_short_flat_stub` and
`scarf_keeps_fitted_seam_without_its_micrometre_neighbor` in the broad
scarf/overhang/arc name diff. Do not weaken their assertions.

After separate GO on tests, demonstrate the committed fixed witness failing
on both lanes before the fix. All new parity comparisons must use complete,
ordered G-code with only the canonical generator banner normalized, including
M73. Require both lanes green at clean tip, no broad pass-to-fail regressions,
and the repository's formatting, native/WASM Clippy, and WASM gates.
