# Classic gap fill chooses the wall filament

## Source boundary

OrcaSlicer v2.5.5 (`3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a`), `src/libslic3r/GCode/ToolOrdering.cpp:155-172`:
`region_filament` classifies an extrusion collection whose role is `erGapFill`
before the mixed inner-wall check. Classic gap fill lies inside the outer wall,
so it uses `inner_wall_filament_id` when `wall_loops > 1` and
`outer_wall_filament_id` with one wall. The same function feeds
`ToolOrdering::collect_extruders` and `LayerTools::extruder`
(`ToolOrdering.cpp:160-180,875-880`), and `GCode.cpp:7233-7252` routes the
chosen collection to that tool.

Commit `8288976d` (v2.5.5) adds the `erGapFill` branch. v2.5.0 used
`outer_wall_filament_id` for a standalone gap-fill collection.

## Rust boundary

- `crates/ares-core/src/project_slice/extrusion_islands/tool_regions.rs`:
  `FillCollectionUsage` records whether every entity is `GapFill`, and
  `RegionToolUsage` records a gap-fill-only collection (including standalone
  thin gap fill) separately from wall presence.
- `crates/ares-core/src/project_slice/gcode_emit/tool_ordering/collect.rs`
  and `crates/ares-core/src/project_slice/gcode_emit/layers/tool_buckets/object.rs`:
  select the inner-wall filament for gap fill when `wall_loops > 1`, else the
  outer-wall filament.
- `crates/ares-core/src/project_slice/gcode_emit/tool_ordering/wiping/source.rs`:
  the same `tool_slot` rule for flush-into collections.

## Verification

Parity test `filament_gap_fill_wall` builds a 20 x 1.9 x 5 mm box and slices
it with classic walls, two filaments, and the outer-wall and inner-wall
filaments distinguished. It compares the tools of Gap infill, Outer wall and
Inner wall blocks against official v2.5.5 for one wall and two walls.
