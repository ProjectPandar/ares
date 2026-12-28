# Direct STL Sliced 3MF `plate_1.json` Bed Type and Print Sequence Metadata

## Upstream Source Boundary
- `OrcaSlicer/src/OrcaSlicer.cpp:7980-8005`: When building `PlateBBoxData` (`Metadata/plate_N.json`) for `--export-3mf`, if `part_plate->get_print_seq() == PrintSequence::ByDefault` (always true for direct STL imports and plates without a plate-level override), OrcaSlicer falls back to `m_print_config.option<ConfigOptionEnum<PrintSequence>>("print_sequence") == PrintSequence::ByObject`. Similarly, if `part_plate->get_bed_type() == btDefault`, OrcaSlicer falls back to `bed_type_to_gcode_string(m_print_config.option<ConfigOptionEnum<BedType>>("curr_bed_type")->value)`.
- `OrcaSlicer/src/libslic3r/PrintConfig.hpp:702-730`: `bed_type_to_gcode_string` maps each `BedType` enum value to its JSON token (`cool_plate`, `eng_plate`, `hot_plate`, `textured_plate`, `textured_cool_plate`, `supertack_plate`).

## Rust Destination Boundary
- `crates/ares-core/src/gcode_processor.rs` + `crates/ares-core/src/gcode_processor/archive.rs`: Extract `SlicedArchive` and sibling archive-metadata structs into a dedicated submodule so `gcode_processor.rs` stays under 400 LOC, and carry `json_bed_type: &'static str` on `SlicedArchive`.
- `crates/ares-core/src/project_slice/archive_plate.rs` & `crates/ares-core/src/project_slice/gcode_emit/archive.rs`: Record the resolved `curr_bed_type` JSON token on `ArchivePlate` and forward it into `SlicedArchive`.
- `crates/ares-core/src/project/export/package.rs`: Expose `json_bed_type(ProjectBedType)` as `pub(crate)` for shared use.
- `crates/ares-core/src/project/export/xml/plate.rs`: When `plate_setting` is `None` (direct STL export paths and unsaved plates), use `archive.print_sequence_by_object` for `is_seq_print` and `archive.json_bed_type` for `bed_type` instead of hardcoded `false` and `"cool_plate"`.

## Included & Deferred Behavior
- **Included:** Global `curr_bed_type` and `print_sequence` fallback for `Metadata/plate_N.json` on direct STL sliced 3MF exports (both arranged and unarranged) and any plate without explicit saved plate metadata.
- **Deferred:** Uninitialized `BBoxData::area` and `BBoxData::layer_height` on `wipe_tower` entries (`ThumbnailData.hpp:53-54`, `OrcaSlicer.cpp:8028`) remain zeroed (`0.0`) as upstream reads uninitialized stack memory.
