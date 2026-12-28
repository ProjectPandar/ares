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
resulting `by_object` state (whether the export ordering prints the planned
tower and objects print sequentially) so later consumers no longer re-derive
it from `Schedule::tower`, which `orchestration/state.rs::build` mutates by
taking it into `EmitState`.

The decision is consumed by:

- `gcode_emit/layers.rs` and `layers/drive.inc` for the sequential pass and
  `printed_objects`;
- `gcode_emit/archive.rs` for `layer_filaments` and archive facts;
- `gcode_emit/chamber.rs` for the flat-print chamber hold area;
- `gcode_emit/conflict.rs` for the fake-tower conflict check, which asks
  whether a tower is *planned* (`schedule.tower`, `Print.cpp` v2.5.0
  `:3950-3955` `has_wipe_tower()`), not whether it is printed: by object
  with one print object and a layer tool change plans the tower, leaves the
  sequential path, and still reports a path conflict between object and
  tower;
- `gcode_emit/machine/first_filaments/used_mask.rs`, `first_filaments.rs`
  and `gcode_emit/header.rs` for the export ordering's filament lists and
  total tool changes.

No other module may ask `print_sequence == ByObject` together with
`schedule.tower.is_none()`/`is_some()` to recover the branch.

## Used filament sets and tower planning

The export ordering and the print-wide tower ordering are distinct:

- `Print::process` builds `set_slice_used_filaments` from the union of every
  instance's unseeded `ToolOrdering(object, -1)` (`Print.cpp:3670-3696`):
  first-layer extruders union for `get_slice_used_filaments(true)` and all
  layer extruders union for `get_slice_used_filaments(false)`. In by-layer
  mode the same setters take `tool_ordering.layers.front().extruders` and
  `tool_ordering.all_extruders()` (`Print.cpp:3809-3814`). These two lists
  feed the header `; filament:` line (`GCode.cpp:4289`), the
  `is_all_bbl_filament` placeholder (`GCode.cpp:4046`), the first-layer TPU
  placeholder and bed-temperature formula (`GCode.cpp:4064`, `:5538`), and
  the multi-extruder printable check (`GCode.cpp:3030`). The header is
  therefore the sorted union over all copies (e.g. `enabled` two objects
  prints `; filament: 1,2`), not the last copy's ordering.
- The wipe tower is always planned from the print-wide ordering
  (`Print.cpp:5241-5253`), with its wiping overrides attached to that
  ordering. Only the export side uses the last instance's ordering
  (`GCode.cpp:3611-3650`), without wiping marks: `has_wipe_tower = planned &&
  last_copy_ordering.has_wipe_tower()`. If the print-wide tower changes and
  the last-copy export ordering ask for different tool changes, clicking
  through the mismatched tool change returns the original's error text
  `Error: WipeTowerIntegration::append_tcr was asked to do a toolchange it
  didn't expect.` (or the empty-first-layer tower error) as a slicing error,
  never a panic.

The schedule exposes `slice_used_filaments` and
`slice_first_layer_filaments` computed once, keeps the print-wide
`tool_ordering` with its planned tower, and keeps the last-copy ordering for
`export_ordering()`. Consumers use the list matching their upstream source:
`header.rs` uses `slice_used_filaments`, `orchestration.rs` passes it to
`archive::fill_limits`, `placeholders`/`first_filaments` use the first-layer
and used lists, `used_mask.rs` uses `export_ordering().all_extruders()`, and
`total_toolchanges` falls back to the print-wide ordering.
