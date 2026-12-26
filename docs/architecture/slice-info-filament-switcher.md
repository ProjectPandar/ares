# Slice Info `has_filament_switcher` Metadata Parity

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:8797-8800`
  (`_BBS_3MF_Exporter::_add_slice_info_config_file_to_archive`): reads
  `config.has("has_filament_switcher") ? config.opt_bool("has_filament_switcher") : false`
  and writes `<metadata key="has_filament_switcher" value="true|false"/>` for each
  valid sliced plate in `Metadata/slice_info.config`.

## Rust Destination Boundary

- `crates/ares-core/src/gcode_processor/archive.rs`: add
  `pub(crate) has_filament_switcher: bool` to `SlicedArchive`.
- `crates/ares-core/src/project_slice/gcode_emit/archive.rs`: compute
  `has_filament_switcher` from the normalized `facts.project_settings`
  (`"has_filament_switcher"` token `"1"` or `"true"`), matching
  `print_sequence_by_object` right beside it.
- `crates/ares-core/src/project/export/xml/slice_info.rs`: interpolate
  `archive.has_filament_switcher` into
  `<metadata key="has_filament_switcher" value="..."/>` instead of the temporary
  hardcoded `"false"` placeholder.

## Included and Deferred Behavior

- **Included:** Reporting the effective `has_filament_switcher` boolean on every
  sliced plate written to `Metadata/slice_info.config` (single-plate saved 3MF,
  multi-plate saved 3MF, and direct STL exports with `--has-filament-switcher=1`).
- **Deferred:** Dynamic nozzle map reporting (`enable_filament_dynamic_map`,
  per-layer nozzle groups, and `Metadata/filament_sequence.json`), handled in a
  separate source-cited slice.
