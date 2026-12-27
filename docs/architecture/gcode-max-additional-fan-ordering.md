# G-code max_additional_fan and ordering-derived export placeholders

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/GCode/ToolOrdering.cpp:1314-1333` (`ToolOrdering::cal_max_additional_fan`): collects the distinct layer-tool filament IDs from `m_layer_tools`; when none exist returns 0. `columns = max(additional_cooling_fan_speed.size(), max_used_filament + 1)`; when `filament_self_index.size() == columns` a column maps to `filament_self_index[column] - 1`, otherwise to its own index. The result is the maximum fan value over columns whose mapped filament is used, read through `ConfigOptionVector::get_at` (out-of-range reads fall back to the first value).
- `OrcaSlicer/src/libslic3r/GCode.cpp:3630-3632,3656-3658,3790`: for `PrintSequence::ByObject`, the maximum is taken over the per-object `ToolOrdering` instances; otherwise it is the single print `ToolOrdering`. The one value is installed as `max_additional_fan` before every template is rendered.
- `OrcaSlicer/src/libslic3r/GCode.cpp:3833-3881`: `is_extruder_used` is a zero-filled logical-filament bool vector sized at least 64, marked from the export `ToolOrdering::all_extruders()` (plus IMEX secondary slots); it is never derived from `Print::object_extruders()`.

## Rust Destination Boundary

- `project_slice/gcode_emit/tool_ordering.rs::ToolOrdering::cal_max_additional_fan` is the single port of `ToolOrdering.cpp:1314-1333`, including the `filament_self_index` column mapping and `get_at` fallback.
- `project_slice/gcode_emit/machine/first_filaments.rs::resolve` computes one `max_additional_fan` from `schedule.tool_ordering` (by layer) or the maximum over `schedule.scoped_orderings` (by object, with the print ordering fallback). `InitialFilaments::insert` installs it alongside the ordering-derived `is_extruder_used` mask into every template context that refreshes writer state; filename rendering also installs the same metadata.
- `placeholders.rs` no longer derives `max_additional_fan` or `is_extruder_used` from the object extruder collector. `layer_gcode.rs` has no separate fan computation or override.

## Included and Deferred Upstream Behavior

- **Included**: layer-tool used-filament set, per-object ordering maximum, `filament_self_index` column mapping for per-variant fan values, `get_at` first-value fallback, and one shared `max_additional_fan` value across start/layer/role/toolchange/end/wipe-tower templates.
- **Deferred**: `ToolOrdering` construction and scheduling changes, dynamic IMEX secondary-slot enumeration beyond the existing export mask path, and template-expression semantics.
