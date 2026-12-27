# By-object wipe tower decision

## Upstream boundary

`GCode::do_export` (`GCode.cpp:3585-3654`, `4639-4760`) decides between the
two by-object output paths from one boolean:

- In by-object mode the prescan loop (`GCode.cpp:3611-3646`) walks
  `print_object_instances_ordering` and leaves `tool_ordering` as the last
  instance's per-object `ToolOrdering(object, initial_extruder_id)`, built
  without custom per-layer filament changes.
- `has_wipe_tower = print.has_wipe_tower() && tool_ordering.has_wipe_tower()`
  (`GCode.cpp:3650`), where `ToolOrdering::has_wipe_tower()` is
  `!m_layer_tools.empty() && m_first_printing_extruder != -1 &&
  m_layer_tools.front().has_wipe_tower` (`ToolOrdering.hpp:321`).
- `GCode.cpp:4639` takes the sequential per-instance branch only for
  `ByObject && !has_wipe_tower`; otherwise `GCode.cpp:4742` prints every
  instance together layer by layer and uses the wipe tower. The same local
  boolean gates the tower mesh in the chamber-hold placeholder
  (`GCode.cpp:4103-4107`) and the tower/wait-position placeholders
  (`GCode.cpp:3800-3827`).
- `DynamicPrintConfig::normalize_fdm_2` (`PrintConfig.cpp:10478-10502`)
  disables the tower by object only when there is more than one print object;
  copies of one object keep it.

Included behavior: the single schedule decision for the export path, tower
activity, tower planning input, printed-object list and filament/tool-change
placeholders. Deferred: none of the wipe tower geometry or tool change
algorithms; they remain unchanged.

## Ares boundary

`gcode_emit/layers/schedule.rs::build` is the compatibility shell that hosts
the decision. The schedule plans the tower with the ordering that upstream
uses, computes the last by-object prescan ordering once, and stores the
resulting `by_object_sequential`/`has_wipe_tower` state so later consumers no
longer re-derive it from `Schedule::tower`, which
`orchestration/state.rs::build` mutates by taking it into `EmitState`.

The decision is consumed by:

- `gcode_emit/layers.rs` and `layers/drive.inc` for the sequential pass and
  `printed_objects`;
- `gcode_emit/archive.rs` for `layer_filaments` and archive facts;
- `gcode_emit/chamber.rs` for the flat-print chamber hold area;
- `gcode_emit/conflict.rs` for the fake-tower conflict check;
- `gcode_emit/machine/first_filaments/used_mask.rs`, `first_filaments.rs`
  and `gcode_emit/header.rs` for the export ordering's filament lists and
  total tool changes.

No other module may ask `print_sequence == ByObject` together with
`schedule.tower.is_none()`/`is_some()` to recover the branch.
