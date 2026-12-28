# Adaptive cubic hook length precision

## Cause

`FillAdaptive.cpp:1932-1935` computes `hook_length = coordf_t(scale_(params.anchor_length))`
and `hook_length_max = coordf_t(scale_(params.anchor_length_max))`.
`coordf_t` is `double` (`libslic3r.h:51`) and `scale_` is division by the
double `SCALING_FACTOR`, so the scaled hook length stays a double.

Ares `fill/adaptive/filler.rs` narrowed both scaled values through `f32` after
the division. For sparse-infill models whose anchor is a percentage of the
line width, that narrowing perturbs the hook end cast to `coord_t` by one
unit. The clipping stage itself matched Native: with `infill_anchor=0`
(no hooks) all affected witnesses' clipped polylines were identical.

## Decision

Keep the scaled hook lengths in `f64` (clamped against `i64::MAX as f64`
instead of through `f32`), without changing Clipper2 clipping or adjusting
individual output coordinates. Hook ends, and therefore adaptive/support
cubic fill polylines, then match Native.
