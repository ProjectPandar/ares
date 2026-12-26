# Active Plate Name Placeholder in G-Code Templates

## Upstream Boundary

- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:2433, 4635`: `_BBS_3MF_Importer` reads `<metadata key="plater_name" value="..."/>` for each `<plate>` (unescaping `&lt;`, `&gt;`, `&amp;` via `xml_unescape` and retaining the last assignment) and stores it into `plate_data_list[plater_id - 1]->plate_name`.
- `OrcaSlicer/src/slic3r/GUI/PartPlate.cpp:4353, 8553`: `PartPlate` propagates the active plate's `plate_name` into `PrintBase::set_plate_name` (`PrintBase.hpp:532-533`).
- `OrcaSlicer/src/libslic3r/GCode.cpp:4043` and `Print.cpp:5658`: `GCode::_do_export` populates `placeholder_parser().set("plate_name", new ConfigOptionString(print.get_plate_name()))` alongside `plate_number` and `model_name`, matching output filename rendering.

## Rust Boundary

- `crates/ares-core/src/project/domain/plate_selection.rs`: Add `Project::current_plate_name(&self) -> &str`, resolving `plater_name` from `model_settings.plates` matched by 1-based `plater_id` (falling back to `current_plate_index()`), taking the last `plater_name` entry (`rfind`).
- `crates/ares-core/src/project_slice/gcode_emit/placeholders.rs:245`: Populate `"plate_name"` from `traversal.project.current_plate_name()` instead of hardcoding `String::new()`.
- `crates/ares-core/src/project_slice/gcode_emit/filename.rs:31-38`: Reuse `project.current_plate_name()` so filename and G-code template placeholders share the same resolution.

## Included

- Resolve `[plate_name]` in all G-code templates (start, layer change, toolchange, end) for single-plate, multi-plate (`--slice 0` and `--slice N`), XML-unescaped entities, and empty-name controls.

## Deferred

- Dynamic GUI plate-name invalidation (`PartPlate::sync_plate_name_to_print`, `PartPlate.cpp:4346-4353`) is UI-side and outside `ares-core`.
