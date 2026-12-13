# SPEC: absent `filament_colour` in a loaded project

## Upstream boundary

`OrcaSlicer.cpp:3855-3862` (CLI colour palette growth), with its count source at
`OrcaSlicer.cpp:1823` and `:1893`:

- `current_filaments_name` is the authored `filament_settings_id` list of the loaded
  project config, and `filament_count` is its length. Neither `filament_colour` nor
  `filament_diameter` supplies the count on this path.
- When the colour option is absent or shorter than `filament_count`,
  `option<ConfigOptionStrings>("filament_colour", true)` materializes the definition
  default (`PrintConfig.cpp:3061-3066`, one entry `#F2754E`;
  `Config.cpp:1725-1745`, `Config.cpp:322-340`) and `resize(filament_count, "#FFFFFF")`
  pads it. An absent colour with two filaments therefore becomes
  `["#F2754E", "#FFFFFF"]`; with one filament, `["#F2754E"]`.
- The growth block runs in the shared CLI preparation before the slice/export branch, so
  the sliced and the unsliced `--export-3mf` routes write the same padded palette.

Deferred, not ported: the GUI bundle path. `Plater.cpp:9463-9465` applies
`FullPrintConfig::defaults()` under the loaded config and `load_config_model` then sizes
`filament_settings_id` to the colour count (`PresetBundle.cpp:6188-6191`, `:6332`),
truncating a colour-less multi-filament project to one. The CLI never takes that path
(`OrcaSlicer.cpp:2897-2903`); no Ares load site below is the GUI bundle. The
`PresetBundle.cpp:6190-6191` throw is unreachable from `FullPrintConfig` defaults on the
GUI path and from the CLI pad on this path, so it is not reproduced.

## Rust destination

Two load boundaries serve slicing and already port this CLI load; both keep their stored
raw palette authoritative for the export writers:

- `project/load/settings.rs` (`resolve`): the loaded-project summary. Its returned raw is
  the palette writers read (`Metadata/plate_1.json`, `Metadata/slice_info.config`,
  `Metadata/project_settings.config`).
- `project/domain/profile_input/three_mf.rs`: the merged effective config for a profile
  slice.

Changes, in `ProjectSettingsRaw::normalize_preset_filament_config`
(`project/raw_settings/filament_variants.rs:96-136`) and at those two boundaries:

1. The `PresetBundleLoad` settings-id count is the colour count when the key is present
   and non-empty, else the decoded `filament_settings_id` length (the CLI count source
   above). The previous `filament_diameter` fallback is removed. An empty authored list
   keeps its existing no-padding rule.
2. An absent or short `filament_colour` is materialized into the returned/merged raw:
   default `["#F2754E"]` from the option definition, resized to the filament count with
   `"#FFFFFF"` fill. This lands in the raw the writers read, matching the CLI pad's
   position before both export routes.

The self-index rule is unchanged: measured output already matches upstream's per-variant
expansion in the witnesses below. The `Refresh` rule (live filament refresh,
`OrcaSlicer.cpp:3516-3548`) is untouched.

## Witnesses

Native-resaved projects (1 and 2 filaments), one edit removing `filament_colour` from
`Metadata/project_settings.config`, then Native slice+export and unsliced export:

- Absent colour equals the colour-present control byte-for-byte in both routes:
  1 filament writes `["#F2754E"]`; 2 filaments write `["#F2754E", "#FFFFFF"]`;
  `filament_settings_id` is never truncated.
- On the base, Ares matches Native for the 1-filament project member but writes empty
  plate/slice-info colours, and for 2 filaments additionally leaves the palette at
  `["#F2754E"]` — both fixed by items 1-2.
- Colour-present projects are controls and stay byte-identical; a loaded project with no
  authored filament selection keeps its empty list.

Existing Ares scaffold replaced: the diameter-count fallback in
`normalize_preset_filament_config` was a temporary shell for a count the upstream CLI
takes from `filament_settings_id`; it is deleted, not retained as a fallback.
