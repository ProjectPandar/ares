# Slicedata fill role flow ratios

## Cause

`slicedata` stores each fill path's geometric `mm3_per_mm`, `width`, and
`height` (`Print.cpp:6148-6176`). Role-specific flow ratios are applied only
when G-code is emitted (`GCode.cpp:9475-9512`): `bottom_solid_infill_flow_ratio`
for `erBottomSurface`, `internal_bridge_flow` for `erInternalBridgeInfill`,
and `top_solid_infill_flow_ratio` for `erTopSolidInfill`.

Ares baked `bottom_solid_infill_flow_ratio` and `internal_bridge_flow` into
`SurfaceFillParams::flow_ratio` during fill materialization
(`group_fills/params/projection.rs:189,231-238`,
`fill_entities/flow.rs:16`) and again when loading cached slicedata. Exported
paths therefore carried ratio-scaled `mm3_per_mm` values that differed from the
original geometric values, for example role 10 in
`imex-plate-routing/head-filament-map.3mf` (original `0.18849557638168335`,
Ares `0.282743364572525` with `internal_bridge_flow = 1.5`).

`InternalBridgeInfill` thick bridges use the circular cross-section formula
`(width * width) * 0.25 * PI` (`Flow.cpp:226-236`), while `BottomSurface`
uses the rounded-rectangle formula `height * (width - height * (1 - 0.25*PI))`.
The geometry must come from those formulas in the cached data; only the G-code
emission multiplies the role ratios.

## Decision

Keep `mm3_per_mm` geometric in fill materialization and exported/loaded
slicedata. Apply `bottom_solid_infill_flow_ratio` and `internal_bridge_flow` in
the G-code motion options alongside `top_solid_infill_flow_ratio`, matching
`GCode.cpp:9475-9512`, so G-code bytes stay unchanged while cached fill paths
match the original.
