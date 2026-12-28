# CLI `different_settings_to_system` After `DynamicPrintConfig::normalize_fdm()`

## Upstream Source Boundary

- `OrcaSlicer/src/OrcaSlicer.cpp:2260`: Inside `load_config_file`, `config.normalize_fdm()` (`OrcaSlicer/src/libslic3r/PrintConfig.cpp:10348-10396`, default `used_filaments = 0`) runs on the loaded CLI preset config before `load_config_file` returns.
- `OrcaSlicer/src/libslic3r/PrintConfig.cpp:10350-10395`: With `used_filaments == 0`, `normalize_fdm()` spreads legacy `extruder` onto default feature selectors, enforces `spiral_mode` overrides (`retract_when_changing_layer`, `filament_retract_when_changing_layer`, `wall_loops = 1`, `alternate_extra_wall = false`, `top_shell_layers = 0`, `sparse_infill_density = 0`), and clamps `resolution = std::max(resolution, 0.001)`.
- `OrcaSlicer/src/OrcaSlicer.cpp:2192-2202,2345`: `cli_different_settings` diffs the post-`normalize_fdm()` loaded config against the inherited system preset stored in `PresetBundle`, whose config only underwent `Preset::normalize()` and therefore retains raw authored values such as `"resolution": "0"` on Prusa MK4S/MK3 profiles.

## Ares Destination Boundary

- `crates/ares-core/src/profiles/project_selection/groups.rs`: In `cli_different_settings`, clone the resolved preset fields into a `ProjectSettingsRaw` and apply the existing `crate::options::project_fdm_normalization::normalize_fdm` before comparing keys present in `parent`.

## Included and Deferred Behavior

- **Included:** `normalize_fdm(0)` mutations (`extruder`, `spiral_mode`, and `resolution` floor) reflected in CLI `different_settings_to_system` columns for `--load-settings` and `--load-filaments` user presets.
- **Deferred:** `used_filaments > 0` prime-tower normalization (`stage2`), which upstream does not execute inside `load_config_file`.

## Compatibility Shell

`cli_different_settings` bridges Ares's raw resolved preset map to upstream's `DynamicPrintConfig::diff`; calling the existing `project_fdm_normalization::normalize_fdm` avoids duplicating any normalization rule.
