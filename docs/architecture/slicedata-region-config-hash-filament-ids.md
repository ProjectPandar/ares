# Slicedata `PrintRegion::config_hash()` Feature Filament ID Parity

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/Print.cpp:120-130,6146`: `PrintRegion::config_hash()` hashes `PrintRegionConfig` fields in declaration order (`ConfigBase::hash()`) and writes the resulting 64-bit hash to each `layer_regions[i].config_hash` entry in `obj_<id>.json` when `--export-slicedata` runs.
- `OrcaSlicer/src/libslic3r/Print.cpp:7015-7032` (`Utils.hpp:77`): `Print::load_cached_data()` compares each cached region's `config_hash` against the target `PrintRegion::config_hash()` and aborts cache load with `CLI_IMPORT_CACHE_DATA_CAN_NOT_USE` (`ret=-56`), falling back to normal slicing on any mismatch.
- `OrcaSlicer/src/libslic3r/PrintConfig.hpp:1452-1670` and `OrcaSlicer/src/libslic3r/PrintObject.cpp:4395-4431`: `PrintRegionConfig` stores resolved 1-based feature filament IDs (`sparse_infill_filament_id`, `outer_wall_filament_id`, `inner_wall_filament_id`, `internal_solid_filament_id`, `top_surface_filament_id`, `bottom_surface_filament_id`) clamped to `1..=num_extruders`.

## Rust Destination Boundary

- `crates/ares-core/src/project_slice/slicedata/config_hash_fields.rs`: replace the six hardcoded `=> 1` placeholders for `sparse_infill_filament_id`, `outer_wall_filament_id`, `inner_wall_filament_id`, `internal_solid_filament_id`, `top_surface_filament_id`, and `bottom_surface_filament_id` with the resolved `RegionOptions` fields (`o.<field>.0 as i64 as u64`).

## Included vs Deferred Behavior

- **Included**:
  - Hashing all six resolved `*_filament_id` fields in `region_config_hash(&RegionOptions)` so multi-extruder objects (extruder > 1), per-feature filament overrides, and painted regions produce bit-identical `config_hash` values in exported `obj_<id>.json` files and cross-load cleanly between Native OrcaSlicer 2.5.0 and Ares without `ret=-56` (`CLI_IMPORT_CACHE_DATA_CAN_NOT_USE`) fallback.
- **Deferred**:
  - Legacy unused `ironing_direction` (`0.0`) and `wall_infill_order` (`0`) `PrintRegionConfig` members that have no active project/CLI setters in OrcaSlicer 2.5.0.

## Temporary Compatibility Shell Replacement

Replaces the six temporary `=> 1` stubs in `crates/ares-core/src/project_slice/slicedata/config_hash_fields.rs` with direct reads of the already-normalized `RegionOptions` feature filament IDs produced by `crates/ares-core/src/options/region_options/merge.rs`.
