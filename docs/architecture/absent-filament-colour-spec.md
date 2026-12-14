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
- The growth block runs inside `CLI::run` (`OrcaSlicer.cpp:1199`) in the shared CLI
  preparation before the slice/export branch, so the sliced and the unsliced
  `--export-3mf` routes write the same padded palette. In that same block the CLI
  resizes the flush matrix to the grown count before computing
  (`OrcaSlicer.cpp:3866`, `:3948`), so growth and matrix rebuild are coupled there.

## GUI and web route (not the CLI growth)

The GUI never enters `CLI::run`, so the palette growth above is CLI-only. On the GUI
route the palette follows the selected filament presets, and the flush matrix is
resized to match before any `auto_calc_flushing_volumes` runs:

- `Tab::select_preset` (`Tab.cpp:7488`) runs `update_compatible` and, for a printer
  change under remember-printer-config, `update_selections` (`Tab.cpp:7740-7742`;
  `PresetBundle.cpp:3914-4003`): `filament_presets` is sized from the stored
  per-printer settings, `filament_colour` is resized to `filament_presets.size()`
  (stored colours, truncated or padded with `#26A69A`, `PresetBundle.cpp:3941-3947`),
  the flush keys are loaded, and `update_multi_material_filament_presets()`
  (`PresetBundle.cpp:4003`, body `:8598-8669`) resizes `flush_volumes_matrix` to
  `num_filaments * num_filaments * nozzle_nums`, preserving the overlapping cells.
  Only then does the printer change run `auto_calc_flushing_volumes(-1)`
  (`Plater.cpp:13035-13036`), whose internal port sizes its matrix by
  `sqrt(init_matrix.size())` (`Plater.cpp:7050`).
- Project load sizes by the colour count itself: `load_config_file_config` reads
  `num_filaments` from `filament_colour` (`PresetBundle.cpp:6188-6192`), applies
  `FullPrintConfig::defaults()` under the loaded config (`Plater.cpp:9463-9465`), and
  after `update_multi_material_filament_presets()` calls
  `set_num_filaments(filament_presets.size())` only when the preset list still exceeds
  the colour vector (`PresetBundle.cpp:6456-6459`); `set_num_filaments`
  (`PresetBundle.cpp:4328-4372`) resizes the colour and map arrays to the preset count
  and calls `update_multi_material_filament_presets()` again. A colour-less
  multi-filament project therefore truncates to one filament on the GUI load route,
  while the CLI pad above keeps the authored count. The CLI never takes the GUI bundle
  path (`OrcaSlicer.cpp:2897-2903`), and the web engine follows the GUI semantics
  (`PresetBundle::full_fff_config` composition): a stored project colour palette must
  never be regrown to the embedded `filament_settings_id` length on that route,
  because the selection — not the embedded list — already sized the palette and the
  flush matrix. The `PresetBundle.cpp:6190-6191` throw is unreachable from
  `FullPrintConfig` defaults on the GUI path and from the CLI pad on the CLI path, so
  it is not reproduced.

## Rust destination

One load boundary serves the CLI slicing/export routes and keeps its stored raw
palette authoritative for the export writers:

- `project/load/settings.rs` (`resolve`): the loaded-project summary. Its returned raw
  is the palette writers read (`Metadata/plate_1.json`,
  `Metadata/slice_info.config`, `Metadata/project_settings.config`).

The profile composition route (`project/domain/profile_input/three_mf.rs`) does not
grow the palette at load time: it is shared by the CLI `--load-filaments` entry and
the GUI/web selection composition, and on the GUI route the grow would pad the
selection-sized palette back to the embedded count while the matrix stays
selection-sized. The CLI profile route keeps the coupled behaviour at slice/export
time instead, where `prepare_palette`/`rebuild_matrix`
(`options/flush_matrix/preparation.rs`, port of `OrcaSlicer.cpp:3855-3866,3948`)
grow the palette and rebuild the matrix together.

Changes, in `ProjectSettingsRaw::normalize_preset_filament_config`
(`project/raw_settings/filament_variants.rs`) and at the direct-load boundary:

1. The `PresetBundleLoad` settings-id count is the colour count when the key is
   present and non-empty, else the decoded `filament_settings_id` length (the CLI
   count source above). The previous `filament_diameter` fallback is removed. An
   empty authored list keeps its existing no-padding rule. This sizes the
   settings-id list only; it does not grow the palette.
2. On the direct-load route only, an absent or short `filament_colour` is
   materialized into the returned raw: default `["#F2754E"]` from the option
   definition, resized to the filament count with `"#FFFFFF"` fill. This lands in
   the raw the writers read, matching the CLI pad's position before both export
   routes. No palette growth runs on the `PresetBundleLoad` normalization shared
   with the GUI composition.

The self-index rule is unchanged: measured output already matches upstream's
per-variant expansion in the witnesses below. The `Refresh` rule (live filament
refresh, `OrcaSlicer.cpp:3516-3548`) is untouched.

## Witnesses

Native-resaved projects (1 and 2 filaments), one edit removing `filament_colour`
from `Metadata/project_settings.config`, then Native slice+export and unsliced
export:

- Absent colour equals the colour-present control byte-for-byte in both routes:
  1 filament writes `["#F2754E"]`; 2 filaments write `["#F2754E", "#FFFFFF"]`;
  `filament_settings_id` is never truncated.
- On the base, Ares matches Native for the 1-filament project member but writes
  empty plate/slice-info colours, and for 2 filaments additionally leaves the
  palette at `["#F2754E"]` — both fixed by items 1-2.
- Colour-present projects are controls and stay byte-identical; a loaded project
  with no authored filament selection keeps its empty list.
- GUI/web route: a 3-filament embedded project whose selection shrinks to one
  filament (never-used single-nozzle printer) keeps a one-entry palette and a
  len-1 flush matrix through a recorded flush recalculation replayed on the
  selection-composed project, instead of regrowing the palette to the embedded
  count and slicing past the len-1 matrix.

Existing Ares scaffold replaced: the diameter-count fallback in
`normalize_preset_filament_config` was a temporary shell for a count the upstream
CLI takes from `filament_settings_id`; it is deleted, not retained as a fallback.
