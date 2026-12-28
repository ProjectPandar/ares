# Full plater config keeps only FullPrintConfig defaults

Status: Accepted slice specification.

## Decision and upstream boundary

Upstream pin: OrcaSlicer v2.5.0-beta `345efec64`.

`PresetBundle::full_fff_config` starts from `FullPrintConfig::defaults()`
(`src/libslic3r/PresetBundle.cpp:5535-5537`), applies the edited process and
printer presets and the project config, and applies filament presets. The
embedded project config reaches the plater's `project_config` only through
`s_project_options` (`PresetBundle.cpp:125-170, 6436`); a stored option that
is neither a project option nor owned by a selected preset and is not a
`FullPrintConfig` member is therefore absent from the full plater config. In
contrast, `PrintConfigDef` contains legacy options such as
`absolute_correction` and `initial_layer_height` (`PrintConfig.cpp:9225,
9271`) whose registry entries have no full-config wire default.

Ares `profiles/project_selection.rs::refresh` replaced every stored unowned key
with `project_refresh::keys::default_value`, producing
`RawConfigValue::Text("")` for those empty-wire definitions; the refreshed
config builder then failed with `invalid Orca option absolute_correction:
invalid numeric prefix` on Creality projects carrying `"2.0"`/`"0.2"`.

| Upstream | Behavior |
| --- | --- |
| `PresetBundle.cpp:5535-5537` | Full config starts with `FullPrintConfig::defaults()`. |
| `PresetBundle.cpp:125-170, 6436` | Only `s_project_options` are imported from the 3MF project config. |
| `PresetBundle.cpp:5571-5595, 5628-5647` | Selected preset configs and full-config collections are applied over the defaults. |
| `PrintConfig.cpp:9225, 9271` | `absolute_correction` and `initial_layer_height` are registered non-full-config floats. |

## Ares destination

`profiles/project_selection.rs::refresh` now uses
`project_refresh::keys::full_config_value` for stored unowned keys: a
`full_config_default` definition receives its default; any other unowned stored
key is removed from `result` rather than given an empty scalar wire value.
Project options, preset-owned keys, `extruder_ams_count`, and the seeded
`extruder_nozzle_stats` path keep their existing handling.

## Included and deferred

Included: refreshed full-config composition for non-full project keys such as
the Creality `config-float-header` and `bbl-layer-object-labels/non-bbl`
projects; the direct CLI route continues to keep its own raw config values.
Deferred: no change to `PrintConfigDef` option registry defaults or CLI config
serialization (covered by `config_float_header_serialization`).
