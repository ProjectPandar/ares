# Full-Density Concentric Fill Flow Ratio Parity

## Upstream Boundary

- `OrcaSlicer/src/libslic3r/GCode.cpp:9480-9486` (`GCode::extrude_path`): multiplies `_mm3_per_mm` by `m_config.bottom_solid_infill_flow_ratio` for every `erBottomSurface` path and by `m_config.internal_bridge_flow` for every `erInternalBridgeInfill` path regardless of infill pattern.
- `OrcaSlicer/src/libslic3r/Fill/FillBase.cpp:207-210` & `FillConcentric.cpp:22,115-205`: emits full-density concentric surfaces via `variable_width` (`ExtrusionPath` / `ExtrusionLoop`) carrying `erBottomSurface` / `erTopSolidInfill` / `erSolidInfill`.

## Rust Destination Boundary

- `crates/ares-core/src/project_slice/fill_entities/concentric.rs`: `append_configured` full-density branch (`variable_width::convert_with_role`) and shared entity materializer (`materialize_entity`).

## Included

- Apply `params.flow_ratio` (pre-baked in `group_fills/params/projection.rs:189,231-238` for `ExtrusionRole::BottomSurface` and `ExtrusionRole::InternalBridgeInfill`) to every `GapFillEntity::Path` and `GapFillEntity::Loop` emitted by the full-density `FillConcentric` branch in `concentric.rs::append_configured`, matching `sparse_domain_entities` in the same file and `spiral_inset.rs:93-95`.
- Preserve `can_reverse = false` when `params.fill_order != ProcessSurfaceFillOrder::Default` and leave layers with `flow_ratio == 1.0` byte-identical.

## Deferred

- Moving `bottom_solid_infill_flow_ratio` and `internal_bridge_flow` out of `prebaked_flow_ratio` into `gcode_emit/motion/extrusion.rs` (kept consistent with existing `flow.rs` and `spiral_inset.rs` pre-baking).
- `FillConcentricInternal` (`concentric.rs::append`), which only emits `MaterializedRole::SolidInfill` (`prebaked_flow_ratio == 1.0`; `internal_solid_infill_flow_ratio` is already applied in `gcode_emit/motion/extrusion.rs`).
