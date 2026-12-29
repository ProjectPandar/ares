# Smoothed infill corners use at least 5 micron tolerance

## Upstream behavior

`FillParams::corner_smoothing()` builds its `CornerSmoothing` from
`corner_smoothing_tolerance(resolution)` (`FillBase.hpp:104` in v2.5.5).
`corner_smoothing_tolerance` returns `max(0.005, resolution)`
(`FillCornerSmoothing.cpp:26,286-288`), so corners are never split finer
than 5 microns even when the configured G-code resolution is 1 micron.
Plane-path fills convert the tolerance through their output line-spacing unit
(`FillPlanePath.cpp:344-348`). Archimedean chords are not smoothed: their step
angle follows the unclamped resolution (`FillPlanePath.cpp:127,226`).

## Ares correction

`crates/ares-core/src/fill/corner_smoothing.rs` provides the same tolerance
helper and all smoothing entry points (cross-hatch, honeycomb, 3D honeycomb,
concentric, trapezoidal tails, lightning outlines, plane paths) apply it
before converting millimetres to lattice units.

## Witness

`tests/parity/infill-corner-tolerance/witness.3mf`: a 20 mm square with
Hilbert-curve sparse infill, `sparse_infill_smooth_factor=50%` and
`resolution=0.001`. Official 2.5.0 emits 15,208 moves; 2.5.5 emits 5,553
because 2.5.0 rounds the 1 micron tolerance instead of clamping it to 5
microns.
