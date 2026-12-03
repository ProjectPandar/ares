# Pre-external wipe uses the unclipped loop tail with scarf

## Upstream boundary

In OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`),
`GCode::extrude_loop` sets `clip_length` to zero while scarf is active,
even when the configured seam gap is positive
(`src/libslic3r/GCode.cpp:8575–8584`). `ExtrusionLoop::clip_end` copies the
loop paths without trimming them at zero distance
(`src/libslic3r/ExtrusionEntity.cpp:330–345`). The pre-external wipe takes
its `next_point` from the last point of those paths, using the penultimate
point when the last point coincides with the seam (`GCode.cpp:8603–8617`).
That point supplies an angle ray and the displacement direction for the
approach (`:8619–8644`). Scarf construction and its own gap trims happen
after pre-wipe emission (`:8661–8667,8729–8735`).

The Rust destination is `emit` and its private `append_wipe_before_external`
helper in `crates/ares-core/src/project_slice/gcode_emit/motion/loop_paths.rs`
on base `56da986054bded227078bbec00165c05ba7b178e`. The scarf branch
(`:36–45`) passes the original paths but the helper applies
`state.options.seam_gap` to reconstruct the ordinary clipped tail
(`:207–221,296–322`). That unconditional reconstruction is the temporary
substitute for upstream's mode-dependent `clip_length`.

## Included behavior

- When `scarf::build` returns an active scarf, derive the pre-wipe ray from
  the untrimmed ordinary loop tail. Keep the existing fallback to the
  penultimate point when the tail coincides with the seam. A configured
  positive gap still reaches the scarf constructor and the later scarf clip;
  it does not trim the loop used for this approach.
- Keep the existing clipped-tail selection outside the active scarf branch.
  Do not change the approach angle, typed nozzle/line-width limit, rotation
  rounding, two-perimeter touching check, or force-no-extrusion approach
  emission. Do not change the fitted ramp split, complementary ramp trim,
  later additive clips, spiral-vase behavior, processor timing, or any
  G-code formatting. No new public interface or fixture-specific handling.

## Narrow-ridge witness and controls

Use the unsliced `target.3mf` (SHA-256
`61bed0af89161988703a39dc835b1610ba9c833768ecdc62bc93e1eec4143c48`).
It is a 2 mm synthetic asymmetric ridge prism exported with a stock-derived
Bambu Lab X1 Carbon 0.4 mm preset: fixed 0.2 mm layers, two Classic walls,
arcs off, rear seam, unconditional external scarf (10 mm, four steps),
0.8 mm seam gap, and `wipe_before_external_loop=1`.

At Z0.4, the zero-gap control's ordinary wall closure runs from printed
`X128.443 Y131.576` to the seam `X128.003 Y131.805`, an edge about 0.496 mm
long. A backward walk of 0.8 mm crosses that edge onto a non-collinear
segment. In both lanes, the target's first differing line is the pre-wipe
approach at line 909: Native emits `G1 X128.149 Y131.432 F30000`, whereas
Ares emits `G1 X128.188 Y131.45 F30000`. The following return to the seam
agrees. These coordinates explain the mismatch; they are not a replacement
for the runtime Native comparison.

Reuse the three matched input controls. Each changes only the named saved
project setting and already matches in both lanes:

| Project | Sole change | Behavior retained |
| --- | --- | --- |
| `zero-gap.3mf` | `seam_gap=0` | Scarf and pre-wipe use the untrimmed tail |
| `scarf-off.3mf` | `seam_slope_type=none` | Ordinary positive-gap pre-wipe |
| `wipe-off.3mf` | `wipe_before_external_loop=0` | Positive-gap scarf without the pre-wipe |

The wide ridge is deferred. Its pre-wipe approach also differs, but its first
stream difference is the total estimated time header (`1m 22s` versus
`1m 23s`). The approach change could affect that estimate; the measurements
do not establish that it explains the header difference. Do not include the
wide ridge in this slice, change time estimation, or mask the header.

## Verification

Register public CLI cases in the existing G-code regression group. Slice the
same input with pinned Native and the Ares CLI in canonical Official and
Seeded environments. Require successful runs and verify the Native witness
includes an active outer-wall scarf and a pre-wipe approach on a noninitial
layer. Assert complete ordered G-code equality with only the canonical
slicer banner normalized, including the timing header and M73 records. Do
not inspect private point sequences in the tests or commit Native output.

Before changing production, show the committed target fails on the
pre-wipe approach in both lanes with all three controls passing. After the
change, require all four inputs to match in both lanes. Retain the existing
pre-external wipe and scarf parity cases; check for regressions in the wider
scarf/wipe set and run formatting, workspace Clippy, and WASM checks.
