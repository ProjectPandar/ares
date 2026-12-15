# Retained filament presets when slicing with a replacement process

## Upstream behavior

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) resolves the saved filament even when the CLI supplies only a process. `CLI::run` in `src/OrcaSlicer.cpp` lines 1880–1893 takes the filament's system name from its inheritance column or its saved name. Lines 2775–2817 look up unreplaced slots for BBL-family projects when no replacement printer is named. `PresetBundle::resolve_system_preset` in `src/libslic3r/PresetBundle.cpp` lines 724–756 returns the installed vendor preset. An unresolved name leaves the imported slot intact. A supplied printer bypasses this lookup even if its name matches the saved printer.

`CLI::run` lines 3509–3510, 3571–3577, 3605–3606 and 3658–3710 apply resolved slots through the filament merge. With empty dirty columns and `--uptodate` off, the saved keys protect matching preset keys. `src/libslic3r/Preset.cpp` lines 1524 and 1558 include the following two options in the filament collection.

- `compatible_prints_condition` defaults to an empty string (`src/libslic3r/PrintConfig.cpp` lines 2239–2243). `CLI::run` lines 3723–3728 assign it to the filament's slot in `compatible_process_expression_group`. An existing destination group alone leaves the source condition unprotected.
- `pellet_flow_coefficient` defaults to a vector containing `0.4157` (`PrintConfig.cpp` lines 3275–3279). `CLI::run` lines 3736–3753 and 3770–3772 apply the ordinary vector by slot. An authored value for that key survives.

`GCode::append_full_config` in `src/libslic3r/GCode.cpp` lines 8370–8378 serializes the effective configuration.

## Rust boundary

For saved BBL-family slicing with a process file alone, supply the installed preset catalog from `crates/ares-cli` on both the selected-plate and all-plates paths. Keep `uptodate` false and the supplied process authoritative. In `crates/ares-core/src/profiles`, use the retained refresh in `entry/load_settings.rs` and the existing name resolution, dirty-key and slot rules in `project_refresh/preset.rs` and `project_refresh/filament/slot.rs`. The current fallback to embedded values alone is a temporary approximation when the CLI has an installation catalog. Preserve catalog-free library calls, explicit printer and filament routes, non-BBL imports, and the G-code writer.

Multi-slot replacement, changes to dirty columns and `--uptodate` behavior are deferred.

## Public behavior

Compare the complete G-code from the saved X1C project against live Native on `--slice 1` and `--slice 0` with a process replacement. Exercise an unknown filament name, a resolvable system parent for that name, a saved expression and a saved flow coefficient. Include a named printer with the process to check the printer bypass. Keep the configuration block in every comparison.
