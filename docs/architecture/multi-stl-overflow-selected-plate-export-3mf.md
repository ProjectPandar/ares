# Multi-STL Overflow Selected-Plate Sliced 3MF Export

## Upstream Source Boundary

- `OrcaSlicer/src/OrcaSlicer.cpp:5619-6094,6500-6600`: Global CLI arrangement places multiple positional STL inputs across `N` plates in `PartPlateList`, and `--slice K` (`K >= 1`) slices only plate `K` (or zero plates when `K > N`).
- `OrcaSlicer/src/OrcaSlicer.cpp:8070-8110` and `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:8450-8540`: `--export-3mf` always writes the complete arranged `Model` (all objects across all plates) and all `N` `<plate>` blocks in `Metadata/model_settings.config`, attaching `Metadata/plate_K.{gcode,gcode.md5,json}` and `gcode_file="Metadata/plate_K.gcode"` only to the sliced plate(s) while keeping unselected plates as unsliced `<plate>` entries with `gcode_file=""`.
- `OrcaSlicer/src/libslic3r/PartPlate.cpp:6589-6605,8422`: `PrintObject` IDs for `Metadata/plate_K.json` start after the highest instance `identify_id` across all plates plus `4 * total_plates`, and increment sequentially by sliced object count across plates.

## Rust Destination Boundary

- `crates/ares-core/src/project_slice/cli_stl.rs`: Capture the full arranged `SavedModel` and per-plate geometric instance assignments when `capture_archive` is enabled for a multi-plate selected-plate STL slice (`selection > 0`), attaching them to `SlicedArchive::arranged_layout`.
- `crates/ares-core/src/project/export/arranged.rs`: Export all objects and all `<plate>` blocks (`plate_count` + `EffectivePlate` records) when `arranged_layout` is present, compute `first_print_object_id` from total arranged plates and the maximum instance `identify_id` across all plates, and advance `plate_json` object IDs by cumulative sliced object count.
- `crates/ares-cli/src/export_3mf/stl.rs` and `crates/ares-cli/src/export_3mf.rs`: Route multi-STL `--slice K --export-3mf` (`K >= 1`) through the multi-plate STL slice path (instead of short-circuiting `K > 1` to unsliced export), falling back to unsliced multi-plate export when `K` exceeds the arranged plate count, and load the preset catalog for `K > 1` sliced exports.

## Included Behavior

- `--slice 1 --export-3mf` on a 2-plate multi-STL overflow exports Plate 1 sliced (`plate_1.{gcode,gcode.md5,json}`) and Plate 2 unsliced with all 5 objects preserved.
- `--slice 2 --export-3mf` on a 2-plate multi-STL overflow exports Plate 1 unsliced and Plate 2 sliced (`plate_2.{gcode,gcode.md5,json}`) with exact `plate_2.json` `bbox_objects` IDs.
- `--slice 3 --export-3mf` on a 2-plate overflow (and `--slice 2` on a 1-plate multi-STL) slices zero plates and exports all arranged plates unsliced.
- `--slice 0 --export-3mf` on a 2-plate multi-STL overflow computes exact `plate_2.json` `bbox_objects` IDs (`first_print_object_id + plate_1_object_count`).

## Deferred Adjacent Behavior

- Multi-format (`OBJ`/`AMF`/mixed `3MF`+`STL`) `--slice K --export-3mf` routes.
- Per-plate thumbnail regeneration differences unrelated to plate membership or object IDs.
