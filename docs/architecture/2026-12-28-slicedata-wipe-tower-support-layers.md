# Slicedata wipe-tower support layers are captured after tool ordering

## Upstream source boundary

- `Print.cpp:5257-5289` (`Print::_make_wipe_tower`): for each tower-only
  `LayerTools` entry (`has_wipe_tower && !has_object && !has_support`), the
  front print object gets a synthetic `SupportLayer` via
  `insert_support_layer(-1, 0, height, print_z, print_z - 0.5 * height)`
  (`PrintObject.cpp:1449-1450`). The layer has id `usize::MAX`, no slices or
  fills, and reports `slice_z = print_z - 0.5 * height`.
- `Print.cpp:6708-6798`: slicedata export serializes those support layers for
  the object that owns them (`m_objects.front()`).

## Ares boundary

- `gcode_emit/layers/schedule.rs::build` installs tower support layers through
  `ToolOrdering::install_tower_support_layers` (`gcode_emit/tool_ordering/tower_support.rs`),
  but `project_slice.rs` captured slicedata before `gcode_emit` ran. Exported
  cache therefore had an empty `support_layers` array for projects with
  tower-only layers.
- `InstalledSupportLayer::for_wipe_tower` also used `slice_z = -1.0`; upstream
  `insert_support_layer` computes `print_z - 0.5 * height`.
- The fix captures slicedata immediately after
  `install_tower_support_layers` inside `schedule::build`, and uses the
  upstream `slice_z` formula for synthetic tower support layers. Slicedata
  objects are captured at the same pipeline point as before, so layer fills,
  sockets and other fields are unchanged; only the tower-created support layers
  are present now.
