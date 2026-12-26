# Object-Start Labels Without Spurious E Reset Under Absolute Extrusion

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/GCodeWriter.cpp:1630-1636`: `GCodeWriter::add_object_start_labels` emits only `m_gcode_label_objects_start` (`EXCLUDE_OBJECT_START`, `M486 S<id>`, or `M624`) and clears the pending string; it never calls `reset_e` or emits `G92 E0`.
- `OrcaSlicer/src/libslic3r/GCodeWriter.cpp:1638-1649`: `GCodeWriter::add_object_end_labels` emits `m_gcode_label_objects_end` (`EXCLUDE_OBJECT_END`, `M486 S-1`, or `M625`) and, when `!this->config.use_relative_e_distances`, appends `reset_e(true)` so absolute extrusion remains consistent if an object is cancelled mid-print.
- `OrcaSlicer/src/libslic3r/GCodeWriter.cpp:1651-1655`: `GCodeWriter::add_object_change_labels` invokes `add_object_end_labels` followed by `add_object_start_labels`.

## Ares Destination Boundary

- `crates/ares-core/src/project_slice/gcode_emit/motion/state/object_labels.rs`:
  - Remove the extra `G92 E0` emission and `state.extruder.e_position = 0.0` reset before `pending_exclude_start` in `append_object_start` so object-start labels match `GCodeWriter::add_object_start_labels` (`GCodeWriter.cpp:1630-1636`) when a preceding brim or skirt finishes within `retraction_minimum_travel` of the object's first extrusion without retracting.
  - Keep the `!state.options.use_relative_e_distances` `travel::reset_e(output, state, true)` calls inside `append_exclude_end` matching `GCodeWriter::add_object_end_labels` (`GCodeWriter.cpp:1638-1649`).

## Included and Deferred Behavior

- **Included**: Object-start label emission (`EXCLUDE_OBJECT_START` on Klipper; `M486 S<id>` on Marlin, Marlin 2, and RepRapFirmware) under absolute extrusion (`use_relative_e_distances = 0`).
- **Deferred**: Object-end label `reset_e(true)` behavior (`append_exclude_end`) and Bambu `M624`/`M625` label encoding remain unchanged.
