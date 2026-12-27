# Object End Labels at the End of a Mixed-Color Sublayer Block (`GCode.cpp:8098-8128`)

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/GCode.cpp:8098-8128`:
  - Each mixed-sublayer instance footer arms the printer-family object-end label (`M625` for BBL, `EXCLUDE_OBJECT_END` for Klipper, `M486 S-1` for Marlin/RepRap).
  - After the extruder's mixed sublayer groups finish, `m_writer.add_object_end_labels(gcode)` flushes the pending end label once, sets `m_nominal_z = print_z`, and sets `m_need_change_layer_lift_z = true` before the layer-end retract/wipe.

## Ares Destination Boundary

- `crates/ares-core/src/project_slice/gcode_emit/layers/tool_entry.rs`:
  - `finish_mixed_tool` already flushes pending object-end labels and restores nominal Z / the layer-change lift flag at the end of a tool pass.
- `crates/ares-core/src/project_slice/gcode_emit/layers/drive.inc`:
  - A chunk belongs to the layer-end tail only when the layer has no mixed sublayer groups (`layer_tools.mixed_sublayers.is_empty()`); every tool pass on a mixed-group layer finishes through `finish_mixed_tool`, and `layer_end::emit_if_missing` emits the tail after all passes.
- `crates/ares-core/src/project_slice/gcode_emit/layers/object_entry.rs` and `layers/support_entry.rs`:
  - Do not emit the layer-end retract/wipe from inside the instance entry for mixed-group layers; the deferred tail flushes pending labels and restores nominal Z first, even when the last tool prints only normal parts.

## Included Upstream Behavior

- Object-end labels for BBL (`M625`), Klipper (`EXCLUDE_OBJECT_END`), and Marlin (`M486 S-1`) flush before the layer-end retract/wipe on mixed-color sublayer layers, including when the layer's last tool prints only normal parts.
- Nominal Z and the layer-change lift flag are restored at the sublayer block exit, including layers followed by a prime tower.

## Deferred Upstream Behavior

- Non-mixed layers keep their existing object-label ordering.
