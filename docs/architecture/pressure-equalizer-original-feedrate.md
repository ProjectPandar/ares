# Pressure-equalizer original feed rate

## Upstream boundary

Pin OrcaSlicer 2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).

`src/libslic3r/GCode/PressureEqualizer.cpp:523-526` records the original line
feed rate before rewriting the start and end feed rates for the pressure
limiter:

- `:523` captures `const float original_feedrate = line.feedrate()`.
- `:525-526` rewrites `line.pos_start[4]` and `line.pos_end[4]` from
  `volumetric_extrusion_rate_start` / `volumetric_extrusion_rate_end` divided
  by `line.volumetric_extrusion_rate`.

The captured value is then used by the accel-then-decel solver:
`:533` computes the original extrusion amount from `original_feedrate`,
`:576` computes `target_max_feedrate` from `original_feedrate`, and
`:579-616` / `:629-640` derive the accel, steady and decel segment positions
from that value. It is the line's original feed rate, not a value recovered
after the start/end feed-rate rewrite.

## Ares boundary

`crates/ares-core/src/project_slice/pressure_equalizer/emitter.rs:201-206`
already captures `original_feedrate` before rewriting `line.pos_start[F]` and
`line.pos_end[F]`, but does not pass it to the split emitter (`:222` discards
it). `pressure_equalizer/emitter/split.rs:26-27` instead reconstructs the
feed rate from the rewritten floating-point endpoint:

`f64::from(line.pos_end[F] * line.volumetric_extrusion_rate) /
 f64::from(line.volumetric_extrusion_rate_end.max(f32::EPSILON))`

The reconstruction rounds the rewritten endpoint and applies an epsilon guard,
so it can differ from the original captured feed rate by an ULP. In the
accel-then-decel path that shifts a segment boundary by one G-code coordinate
step (0.001 mm) when the coordinate lies on a three-decimal rounding boundary.
The fix is to pass the pre-rewrite `original_feedrate` into
`emit_accel_then_decel` and use it for `original_extrusion` and
`target_max_feedrate`, matching `PressureEqualizer.cpp:523,533,576`.

## Scope

Only the original-feed-rate value used by the accel-then-decel split is
changed. The rate limiter, single-slope fallback, pressure-equalizer marker
emission, cooling buffer and motion emission are unchanged. The witness is a
CORE ONE project sliced with `--max-volumetric-extrusion-rate-slope 0.5`,
where the split coordinate on layer Z5.2 differs by 0.001 mm; both official
and seeded Native references must match the public API and CLI output after
normalising only the generator banner line.
