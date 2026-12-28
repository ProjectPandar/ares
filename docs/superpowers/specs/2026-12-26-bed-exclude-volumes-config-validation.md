# Bed Collision-Volume Configuration Validation

## Upstream Source Boundary
- `OrcaSlicer/src/libslic3r/PrintConfig.cpp:12445-12462`: `Slic3r::validate(const FullPrintConfig&, bool)` collision-volume definition and toolhead-offset checks
- `OrcaSlicer/src/OrcaSlicer.cpp:4276-4284, 8230`: `Param values in 3mf/config error:` (`CLI_CONFIG_INVALID_VALUES`, `-18`) and CLI pre-load config validation

## Ares Destination Boundary
- `crates/ares-core/src/options/validation/loaded/bed_exclude_volumes.rs`: port the three `PrintConfig.cpp:12445-12462` checks reusing `options::bed_exclusion::{collision_volumes_configured, is_valid_bed_exclude_volumes_string}`.
- `crates/ares-core/src/options/validation/loaded/project.rs`: merge collision-volume validation errors into `ProjectSettings::loaded_config_errors`.
- `crates/ares-core/src/options/validation/aggregate.rs`: merge collision-volume validation errors into `SliceOptions::validate_fff_options`.

## Included Upstream Behavior
- When `bed_exclude_volume_mode != PerExtruder`, `!bed_exclude_volumes.is_empty()`, and `!is_valid_bed_exclude_volumes_string(bed_exclude_volumes, printable_height)`: record `"bed_exclude_volumes" -> "Invalid collision volume definition."`.
- When `has_bed_exclude_volumes` and `bed_exclude_volume_mode == ToolheadOffset` and `extruder_offset.len() < nozzle_diameter.len()`: record `"extruder_offset" -> "A nozzle offset is required for every extruder when toolhead-relative collision volumes are enabled."`.
- When `has_bed_exclude_volumes` and `bed_exclude_volume_mode == PerExtruder` and any entry in `extruder_bed_exclude_volumes` fails `is_valid_bed_exclude_volumes_string(entry, printable_height)`: record `"extruder_bed_exclude_volumes" -> "Invalid per-extruder collision volume definition."`.

## Deferred Adjacent Behavior
- GUI preset-tab live error badge styling.
