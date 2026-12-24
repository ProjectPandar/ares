# S336: open overhang walls keep their inner-wall tool

## OrcaSlicer boundary

- `src/libslic3r/PerimeterGenerator.cpp:546-566,595`: Arachne open wall
  `ExtrusionMultiPath`s inherit `inset_idx` from the source extrusion line.
- `src/libslic3r/ExtrusionEntity.hpp:167-170`: `is_inner_wall` reads
  `inset_idx` when non-negative and otherwise falls back to `erPerimeter`.
- `src/libslic3r/GCode.cpp:7233-7252` and `ToolOrdering.cpp:144-177`: mixed
  wall collections split by `is_inner_wall`, not by the path role, so an
  overhang segment cut from an inner wall uses `inner_wall_filament_id`.

## Rust boundary

- `perimeters/classic/entity_collections/types.rs`: `ExtrusionMultiPath` now
  carries `inset_idx`; `ExtrusionEntity::inset_idx` returns it.
- `perimeters/arachne/traverse.rs`: open Arachne wall multi-paths store
  `extrusion.inset_index`.
- `extrusion_islands/tool_regions.rs`: `is_inner_wall` lives next to
  `wall_role`; both `tool_regions::collect` and
  `gcode_emit/layers/tool_buckets/object.rs` use it for wall splitting and
  single-tool wall selection.

Verification: `sweep_parity/s336_overhang_wall_tool.rs` compares the full
G-code and report for `extruder_idler.obj` with `outer_wall_filament_id=2`
against Native; the old role-based split differs and the new output is fully
equal.
