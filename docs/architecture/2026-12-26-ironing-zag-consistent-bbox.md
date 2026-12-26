# Ironing Consistent-Pattern Extended Object Bounding Box

## Upstream Boundary

- `OrcaSlicer/src/libslic3r/Fill/Fill.cpp:1792, 1805` (`Layer::make_ironing`): calls `f->set_bounding_box(this->object()->bounding_box())` on both the initial filler and every replacement filler created when `f_pattern != ironing_params.pattern`.
- `OrcaSlicer/src/libslic3r/Fill/FillRectilinear.hpp:193-224`: `FillZigZag`, `FillCrossZag`, and `FillLockedZag` inherit `FillRectilinear::fill_surface` (used by monotonic ironing) and override `has_consistent_pattern() const override { return true; }`.
- `OrcaSlicer/src/libslic3r/Fill/FillRectilinear.cpp:2788-2793`: inside `FillRectilinear::_fill_surface_single`, before the monotonic vs non-monotonic branch, `if (this->has_consistent_pattern())` swaps `bounding_box` from `poly_with_offset.bounding_box_src()` to `this->extended_object_bounding_box()` translated to the rotated box center.

## Rust Destination Boundary

- `crates/ares-core/src/project_slice/fill_entities.rs` (`prepare_object_layers`): compute `object_bounds::object(...)` (`PrintObject::bounding_box()`) once per object when either grid multiline or ironing is active and pass it into `finish::layer` / `finish::ironing_only`.
- `crates/ares-core/src/project_slice/fill_entities/finish.rs`: forward `object_bounding_box` in both the direct and plugin-observed ironing paths into `ironing::SpanGeneration`.
- `crates/ares-core/src/project_slice/fill_entities/ironing/spans.rs` & `ironing.rs`: pass `object_bounding_box` into `ironing::Input`; in the rectilinear/zag ironing arm, set `consistent_pattern: input.region.ironing_pattern.has_consistent_pattern()` and apply `.with_bounding_box(input.object_bounding_box)` on `MonotonicFillParams`.

## Included

- Supplying `PrintObject::bounding_box()` (`object_bounds::object`) to `Layer::make_ironing` monotonic rectilinear/zag fills.
- Setting `consistent_pattern = true` for `ZigZag`, `CrossZag`, and `LockedZag` ironing so vertical-line grid alignment uses `extended_object_bounding_box()` rather than the per-surface bounding box.
- Preserving byte-identical output for `Rectilinear` and `AlignedRectilinear` ironing (`has_consistent_pattern() == false`, `reference_point = bounds.center() == (0, 0)`).

## Deferred

- Non-rectilinear ironing patterns routed through `ironing::surface::polylines` (`FillBase.cpp:40-77`); their `SurfaceCall` already uses the centered `(0, 0)` reference point and none of them override `has_consistent_pattern()`.
- Crash-class upstream ironing patterns (`AdaptiveCubic`, `SupportCubic`, `Lightning`, `ThreeDHoneycomb`) keep their existing bounded `UnsupportedProjectFeature` guard.
