# Per-object skirt only on tool-order layers marked for skirt

Status: fix slice for the sweep 8 `perobject` + `draft_shield=enabled` + `skirt_loops=2` family.

## Source boundary

- Upstream `ToolOrdering::mark_skirt_layers` (`OrcaSlicer/src/libslic3r/GCode/ToolOrdering.cpp:3216-3255`) sets `LayerTools::has_skirt` on object layers and on intervening extrusion layers needed to respect `max_layer_height`; support-only layers without an object are not marked unless that gap walk selects them. The per-object skirt gate is `GCode::generate_object_skirt_group` (`GCode.cpp:5997-6016`): it returns immediately unless `skirt_type == stPerObject`, `layer_tools.has_skirt`, and the group has a skirt; then it clones `layer_tools` for the single extruder and calls `generate_skirt`.
- Rust already builds the same `SkirtSchedule` (`layers/skirt_schedule.rs`, port of `mark_skirt_layers`) for combined skirts. But `layers/object_skirt.rs` only checked the plan layer limit and per-group done Z; it never consulted the tool-order `has_skirt` mark. As a result per-object skirts were emitted on support-only layers where Native suppresses them (and with draft shield infinite layer limit this is every such layer).

## Witness and RED

`planar-auto-brim-support/outer-grid.3mf` with only `draft_shield=enabled`, `skirt_loops=2`, `skirt_type=perobject` (original values `disabled`, `0`, `combined`): Native emits 75 `;TYPE:Skirt` blocks, Ares 102; the first difference is the extra Ares skirt before the support-only object label. `support-contact-overlap/x1c-two-layer-raft.3mf` shows the same missing-object-label/extra-skirt symptom. The sweep 8 family also includes the same three-option minimal set on `mixed-filament-runtime/curve-default.3mf`, where Native aborts on the per-object draft-shield height (Flow spacing) while Ares emitted a second skirt with `; LAYER_HEIGHT: 9.8` and negative flow; that height bookkeeping shares this boundary.

## Fix boundary

- Add `SkirtSchedule::has_skirt_at(print_z)` to read the marked tool-order layer flag without advancing the combined-skirt schedule.
- Pass the chunk `layer_z` flag through `drive.inc`, `tool_entry.rs`, and `object_skirt.rs`; `object_skirt::emit` returns before emitting when `!layer_tools.has_skirt`, matching `GCode.cpp:6004`. The per-group done tracking and geometry are unchanged.
- `SkirtPlan::emit_group` now applies the route window from `GCode::generate_skirt` (`GCode.cpp:5941,5976-5979`): `use_external_mp` is true during the per-object skirt loops and false afterwards, and the first layer arms `avoid_crossing_disabled_once` when the loop range starts at 0. Without this the first travel into a per-object draft-shield skirt used the internal boundary under `reduce_crossing_wall` and skipped the intermediate boundary exit point (`medial-endpoint-zero/beam0-control.3mf`).
