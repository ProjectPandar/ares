# Saved Project Filament Vector Extension in G-code Config Block

Source-cited Rust rewrite slice of OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) covering short saved `filament_ids`, `filament_nozzle_map`, and `filament_volume_map` extension when slicing saved 3MF projects.

## 1. Saved `filament_ids` Extension on System Preset Refresh

- **Upstream boundary**:
  - `OrcaSlicer/src/OrcaSlicer.cpp:2793-2818` (`CLI::run` system filament refresh collects `load_filaments_id` from `project_filament_ids->values[index]` when `index < project_filament_ids->size()`, else `""`).
  - `OrcaSlicer/src/OrcaSlicer.cpp:3616-3622` (`CLI::run` filament merge loop creates `filament_ids` via `m_print_config.option("filament_ids", true)` — default `[""]` per `PrintConfig.cpp:3640` — calls `opt_filament_ids->resize(filament_count, filament_id_setting)`, and writes slot `filament_index - 1`).
  - `OrcaSlicer/src/libslic3r/Config.hpp:687-717` (`ConfigOptionVector::resize` duplicates `this->values.front()` when non-empty, or `opt_default` when empty).
- **Rust destination**: `crates/ares-core/src/profiles/project_refresh/preset.rs` and `crates/ares-core/src/profiles/project_refresh/filament.rs`.
- **Included**: Populate `filament_ids` entries for every system-refreshed filament slot (not only explicit `--uptodate-filaments`), create the default `[""]` entry when `filament_ids` is absent from the saved project, resize short `filament_ids` vectors to `filament_count` by duplicating `values.first()` when non-empty, and leave unrefreshed projects untouched.
- **Deferred**: GUI `PresetBundle::load_selections` filament ID synchronization outside CLI project refresh.

## 2. Static `filament_nozzle_map` / `filament_volume_map` Extension on Mixed Multi-Extruder Prints

- **Upstream boundary**:
  - `OrcaSlicer/src/libslic3r/GCode/ToolOrdering.cpp:1767-1774` (`fmmManual && !has_multiple_nozzle`) and `ToolOrdering.cpp:1798-1804` (`has_multiple_extruder && !print->is_BBL_printer()`): both build `LayeredNozzleGroupResult` directly from the extruder map without gating on `filament_is_mixed`.
  - `OrcaSlicer/src/libslic3r/GCode/ToolOrdering.cpp:3075-3090` and `OrcaSlicer/src/libslic3r/Print.cpp:4661-4681` (`Print::update_filament_maps_to_config`): synthesize filament-count-sized `filament_map`, `filament_volume_map`, and `filament_nozzle_map` and write them back to `m_ori_full_print_config` and `m_config` for the G-code config block.
- **Rust destination**: `crates/ares-core/src/options/project_variants/filament_maps.rs`.
- **Included**: Remove the over-broad `mixed && physical_count > 1` bailout in `update_static_filament_maps` so static single-nozzle-per-head `Manual` and non-BBL multi-extruder routes publish full-length `filament_nozzle_map` and `filament_volume_map` when `filament_is_mixed` has a mixed slot.
- **Deferred**: Multi-nozzle (`extruder_max_nozzle_count > 1`) `Manual` grouping with mixed filaments (`calc_filament_group_for_manual_multi_nozzle` + mixed slots).
