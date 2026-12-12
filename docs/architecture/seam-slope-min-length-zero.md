# Seam slope at zero minimum length

## Verification basis

The tracked fixture
`tests/parity/sparse-pattern-solid-anchor/mk4-stock.3mf`
slices byte-identically (apart from the generator banner line)
with `seam_slope_type=all` at the default
`seam_slope_min_length=20` and at `=1`, in both lanes. With
`seam_slope_min_length=0` the output diverges at the first
seam of the second layer (Z0.4): the seam-adjacent point is
`X130.561 Y108.333` from the pinned release and
`X130.6 Y108.326` here, and the same two points recur on
every layer. `seam_slope_type=external` with zero minimum
length diverges the same way, and
`seam_slope_entire_loop=1` combined with zero minimum length
diverges over the whole loop (the scarf slope is missing
entirely here). The zero-length controls on the same inputs
match when the minimum length is positive.

## Upstream producer

- `PrintConfig.cpp:6631-6639` defines
  `seam_slope_min_length` (coFloat, minimum 0, default 20);
  its tooltip states that zero effectively disables the
  scarf slope.
- `GCode.cpp:8557-8569` computes `enable_seam_slope` from
  the slope type, the loop role and the conditional gates.
  No minimum-length condition participates.
- `GCode.cpp:8576-8579` applies the ordinary loop clip only
  when the slope is not enabled:
  `clip_length = m_enable_loop_clipping && !enable_seam_slope ? seam_gap : 0`.
- `GCode.cpp:8696-8731` takes the slope branch whenever
  `enable_seam_slope` holds, computes
  `slope_min_length = slope_entire_loop ? loop_length : min(seam_slope_min_length.value, loop_length)`
  (`:8724`), constructs `ExtrusionLoopSloped` (`:8730`) and
  calls `clip_slope(seam_gap)` (`:8731`).
- `ExtrusionEntity.cpp:530-618` constructs the sloped loop:
  `trim_seam_ends(original_paths, seam_path_tolerance)`
  (`:536`, tolerance `scale_(0.05)` at `:445`, body
  `:447-481`) runs first; with `slope_min_length = 0` the
  slope loop condition `remaining_length > 0` (`:593`) is
  false at once, so no slope segments are created and every
  trimmed path is emitted flat (`:618`); `clip_slope` then
  clips empty start/end lists, which is a no-op. The
  constructor's `assert(start_ratio == 1)` is not ported
  (it is false exactly in this degenerate case).

## Ares boundary

- `crates/ares-core/src/project_slice/gcode_emit/motion/scarf.rs:47`
  returns `None` when `options.scarf.min_length <= 0.0`, and
  `:80` returns `None` again when the computed
  `slope_length <= 0.0`. Both returns take the ordinary
  clipped loop path in `motion/loop_paths.rs`, whose caller
  already disables that clip when a scarf loop is built
  (`loop_paths.rs:46`, citing `GCode.cpp:8579`).
- Everything past those returns already mirrors the
  upstream constructor: `scarf/trim.rs` ports
  `trim_seam_ends`, the slope loop is guarded by
  `remaining > 0.0`, the front/end clips no-op on empty
  lists, and the wipe paths for empty ends are the trimmed
  paths.

## Port

Remove both returns in `scarf.rs` and nothing else: with
`seam_slope_min_length = 0` and `seam_slope_entire_loop`
unset, `slope_length` is 0, `trim::prepare` still trims
the seam ends, the slope loop never runs, and the trimmed
flat paths are emitted with the ordinary clip disabled by
the existing caller, mirroring `GCode.cpp:8724-8731` and
`ExtrusionEntity.cpp:530-618` straight through. With
`seam_slope_entire_loop` set, the slope length is the loop
length exactly as upstream `:8724` computes it. The
`steps == 0` guard stays in place.

## Witness

Tests in
`crates/ares-cli/tests/orca_parity/scarf_min_length_zero.rs`
cover, with whole-G-code comparison in both lanes on the
mk4 fixture: `seam_slope_type=all` with
`seam_slope_min_length=0`, `seam_slope_type=external` with
zero, `seam_slope_entire_loop=1` with zero, and a positive
minimum-length control (`=1`).

## Deferred

- `seam_slope_steps=0` keeps the existing guard. The pinned
  release rejects it at command-line validation
  (`seam_slope_steps: 0 not in range [1, ...]`, exit 254)
  before slicing, as does this CLI.
- Negative minimum lengths are likewise rejected at
  command-line validation (`not in range [0, ...]`, exit
  254) in both, so no witness is added for them; the ported
  flow would treat a negative computed slope length
  exactly like zero.
