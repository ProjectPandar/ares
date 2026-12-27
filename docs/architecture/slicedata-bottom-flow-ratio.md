# Fill flow ratios at G-code emission

`GCode.cpp:9475-9506` applies flow ratios once, while writing an extrusion path:
`print_flow_ratio`, `filament_flow_ratio`, the role-specific
`top_solid_infill_flow_ratio` (`:9478`) and, in the same role branch,
`bottom_solid_infill_flow_ratio` and `internal_bridge_flow` (`:9479-9485`);
scarf slopes and `set_other_flow_ratios` alternatives follow. `ExtrusionPath::mm3_per_mm`
stored in the fill layer stays the raw flow volume (before those ratios), which is
also what `--export-slicedata` serializes (`Print.cpp:6072-6090`).

Ares' `project_slice/gcode_emit/motion/extrusion.rs::effective_flow` now applies
`bottom_solid_infill_flow_ratio` for `Bottom surface` and `internal_bridge_flow` for
`Internal Bridge` at emission time alongside `top_solid_infill_flow_ratio`. The
region-resolved values are carried in `MotionOptions` (`motion/options/build/region.rs`),
so speed limits, volumetric-speed checks, adaptive pressure advance and small-area
flow all see the same effective flow as Native.

The previous pre-bake plumbing is removed: `SurfaceFillParams::flow_ratio`,
`group_fills::prebaked_flow_ratio`, `fill_entities/flow.rs` scaling,
`fill_entities/concentric.rs::materialize_entity` scaling,
`fill_entities/spiral_inset.rs::apply_flow_ratio`, and the slicedata capture/load
special cases. `slicedata/capture/convert.rs::fill_path` and
`slicedata/load/convert.rs::fill_path` pass `mm3_per_mm` through unchanged; the
emitter's effective flow supplies the final cross-section.

Verification: G-code and exported slicedata match Native on projects whose
`bottom_solid_infill_flow_ratio`/`internal_bridge_flow` differ from 1, including
volumetric-speed limiting, adaptive pressure advance, small-area compensation and
flush-into-infill projects, plus projects with both ratios at 1.2/1.3.
