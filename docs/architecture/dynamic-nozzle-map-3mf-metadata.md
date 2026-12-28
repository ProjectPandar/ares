# Dynamic Nozzle Map Sliced 3MF Metadata Parity

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:758-778, 790-792`: stamps each
  used filament's `group_id`, `nozzle_diameter`, and `nozzle_volume_type` from
  `result->nozzle_group_result->get_nozzles_for_filament(filament_id)` and
  copies `LayeredNozzleGroupResult` onto `PlateData::nozzle_group_result`.
- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:8675-8684`
  (`_BBS_3MF_Exporter::_add_filament_sequence_file_to_archive`): writes
  `Metadata/filament_sequence.json` using `"filament_sequence"` when
  `plate_data->nozzle_group_result->is_support_dynamic_nozzle_map()` is true
  and `"sequence"` otherwise, alongside `"nozzle_sequence"` and
  `"optimal_assignment"`.
- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:8793-8796, 8905-8965`
  (`_BBS_3MF_Exporter::_add_slice_info_config_file_to_archive`): writes
  `<metadata key="enable_filament_dynamic_map" value="true|false"/>`, comma-joined
  `group_id`s per `<filament>`, and the union of used `<nozzle>` elements from
  `nozzle_group_result->get_used_nozzles_in_extruder()`.
- `OrcaSlicer/src/libslic3r/GCode.cpp:3421, 4969-5037, 6732-6733, 10900-10919`
  (`GCode::update_layer_related_config`, `GCode::export_layer_filaments`):
  each emitted layer updates `m_config.filament_map` from
  `group_result->get_extruder_map(false, m_layer_index)`, so the final layer's
  1-based extruder map drives `nozzle_change_sequence` and `optimal_assignment`
  when `Print.cpp:4017` calls `export_layer_filaments`.
- `OrcaSlicer/src/libslic3r/MultiNozzleUtils.cpp:169, 269-293, 390-415`:
  `LayeredNozzleGroupResult::is_support_dynamic_nozzle_map()`,
  `get_used_nozzles_in_extruder()`, and `get_nozzles_for_filament()`.

## Rust Destination Boundary

- `crates/ares-core/src/project_slice/archive_plate.rs`: add
  `pub(crate) enable_filament_dynamic_map: bool` to `ArchivePlate`.
- `crates/ares-core/src/gcode_processor/archive.rs`: add
  `pub(crate) enable_filament_dynamic_map: bool` to `SlicedArchive`.
- `crates/ares-core/src/project_slice/gcode_emit/archive.rs`: capture
  `enable_filament_dynamic_map` from `schedule.tool_ordering.layered_group`,
  and when dynamic, source `sequence_map` from
  `layered_group.extruder_map_1based(last_layer_id)` matching
  `GCode::update_layer_related_config` at the end of emission.
- `crates/ares-core/src/project_slice/gcode_emit/archive/slice_info.rs`: when
  `schedule.tool_ordering.layered_group` is dynamic, stamp each filament slot
  from `layered_group.nozzles_for_filament(slot)` so every filament's
  `group_id` union and `used_nozzles` match `MultiNozzleUtils.cpp:269-293,390-415`.
- `crates/ares-core/src/project/export/xml/slice_info.rs`: emit
  `archive.enable_filament_dynamic_map` in `Metadata/slice_info.config` instead
  of the temporary hardcoded `"false"` placeholder.
- `crates/ares-core/src/project/export.rs`,
  `crates/ares-core/src/project/export/arranged.rs`,
  `crates/ares-core/src/project/export/sliced/member.rs`, and
  `crates/ares-core/src/project/export/xml.rs`: carry
  `enable_filament_dynamic_map` on `SlicedMembers` and write
  `"filament_sequence"` (in alphabetical JSON key order) when true and
  `"sequence"` otherwise.

## Included and Deferred Behavior

- **Included:** Dynamic nozzle map reporting in `Metadata/slice_info.config`
  (`enable_filament_dynamic_map`, multi-nozzle filament `group_id`s, all used
  `<nozzle>` entries) and `Metadata/filament_sequence.json`
  (`"filament_sequence"` key and last-layer `optimal_assignment` /
  `nozzle_sequence`), while keeping static and non-H2C plates byte-identical.
- **Deferred:** Device-side `StaticNozzleGroupResult` reloading on unsliced
  re-import (`bbs_3mf.cpp:788-790`), which is already outside sliced 3MF export.
