# ARD 0132: Empty command-line vector values read the registered default

## Upstream boundary

- `DynamicConfig::read_cli` (`Config.cpp:1784-1925`) gets or creates a vector option
  with its `PrintConfigDef` default, clears it on the first occurrence
  (`Config.cpp:1871-1876`), and calls `ConfigOptionVector::deserialize("", true)`. An
  empty operand contributes no elements, leaving an empty vector whose cleared storage
  still holds the registered default. Later `get_at()`/`front()` reads
  (`Config.hpp:676-682`) return that default on the Native 2.5.0 build; this is a formal
  undefined read, not a supported contract.
- `ConfigOptionStrings::deserialize` (`Config.hpp:1225-1229`, `Config.cpp:173-176`)
  returns without appending for an empty operand. A second `--load-settings ""` or
  `--load-filaments ""` therefore adds no file label; interior and trailing `;` still
  produce empty labels.
- Non-variant fields that enumerate the vector directly see the empty size when empty:
  `GCode.cpp:10921-10928` returns from the variant placeholder update when
  `filament_type` is empty, keeping the base placeholders (`nozzle_temperature_*`
  defaults) intact.
- CLI overrides are applied after the loaded presets (`OrcaSlicer.cpp:4168`) while the
  CLI's `filament_count` was fixed earlier (`OrcaSlicer.cpp:1893,2528-2529`);
  `different_settings_to_system` columns (`:3202-3205`) and mixed/filament metadata
  remain sized to the loaded filament count even when `filament_settings_id` is empty.

## Native evidence (2.5.0, `--debug 0`, `--load-settings machine;process --load-filaments pla`)

| Case | Native result |
|---|---|
| Empty value for the 13 non-crashing `coFloatsOrPercents` options (`bridge_acceleration`, `initial_layer_travel_acceleration/jerk/speed`, `internal_solid_infill_acceleration`, `overhang_1_4_speed`/`2_4`/`3_4`/`4_4`, `small_support_perimeter_speed`, `small_perimeter_speed`, `sparse_infill_acceleration`) | exit 0; slice uses the registered default; export-settings keeps `[]` and records the key in `different_settings_to_system`; export-stl succeeds |
| `internal_bridge_speed ""` | slice SIGSEGV (`-11`); refusal kept |
| `cool_plate_temp`, `cool_plate_temp_initial_layer`, `filament_type`, `nozzle_temperature`, `nozzle_temperature_initial_layer`, `temperature_vitrification`, `printable_area` empty | exit 0 with registered defaults on slice/settings/stl; export-settings keeps `[]` |
| Second `--load-settings ""` or `--load-filaments ""` after valid files | exit 0, loaded files unchanged |
| `--filament-settings-id ""` | exit 0; exported `filament_settings_id` is `[]`, while `inherits_group`/`different_settings_to_system` keep the loaded column count and mixed/flush metadata keep the loaded filament count; G-code matches |
| `extruder_type ""` / `nozzle_volume_type ""` | Native crash (SIGSEGV); refusal kept |
| `plugins ""`, `slicing_pipeline_plugin ""` | plugin capability boundary, deferred |
| `material_correction ""`, `relative_correction ""` | later option admission |

## Decision

- Empty command-line vector overrides stay empty in the raw project settings and the
  exported settings JSON, and still record their dirty column. Slicing reads use the
  registered `PrintConfigDef` default through key-aware empty-vector fallbacks
  (`vector_at::fop_at`/`fop_value_at`, `vector_at::str_def`) and the Native
  `filament_type` empty variant-placeholder early return. `internal_bridge_speed` stays
  refused because Native crashes before producing output.
- `--load-settings`/`--load-filaments` operands decode through the Native coStrings-list
  decoder (`decode_string_vector`): an empty occurrence appends no labels, while
  interior/trailing `;` preserve empty slots.
- CLI overrides preserve the loaded filament count for preset bookkeeping columns,
  mixed metadata, flush preparation, and `inherits_group` (`loaded + 2`); the changed
  column recorder uses the existing column width instead of a post-override
  `filament_settings_id` length.

Included: the listed empty-value routes and their tests. Deferred: plugin options, calibration correction options, and
Native-crashing enum/volume options.
