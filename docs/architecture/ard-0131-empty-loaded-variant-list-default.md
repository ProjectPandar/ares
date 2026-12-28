# ARD 0131: Empty loaded filament variant lists take the registered default

## Upstream boundary

- `OrcaSlicer.cpp:3736-3773` applies each loaded filament file option. For a key in
  `filament_options_with_variant`, it calls
  `ConfigOptionVector::set_with_restore(..., skip_error = true)` (`:3753-3759`).
- `Config.hpp:542-581` defines `set_with_restore`. When the source vector size differs
  from `restore_index.size()` and `skip_error` is true, `:563-566` reads
  `other->values.front()` and resizes the source to `restore_index.size()` with that
  value. `restore_index` is the loaded file's variant count
  (`OrcaSlicer.cpp:3635-3639`, `:3754-3755`).
- `ConfigBase::load_from_json` (`Config.cpp:875-1120`) creates a vector option with its
  registered `PrintConfigDef` default and clears it for an empty JSON array (`[]`) or an
  array whose empty string decodes to an empty wire (`[""]`, scalar kinds). The cleared
  vector still has the default value in its storage, so `front()` returns the registered
  default. This is formally an undefined read, but stable on the Native 2.5.0 build.
- The rule is limited to `filament_options_with_variant` (`PrintConfig.cpp` key list).
  Non-variant filament vectors use `ConfigOptionVector::set_at`
  (`OrcaSlicer.cpp:3770-3771`, `Config.hpp:451-472`), which throws on an empty source
  (`:465-466`) and remains the explicit refusal documented in ARD-0114/ARD-0128.

## Native evidence (2.5.0, `--debug 0`)

| Case | Native result |
|---|---|
| `--load-filaments f1;f2`, f1 `nozzle_temperature` 210, f2 `[]` or `[""]` | both filaments get `210,200` (default 200 for f2) |
| Same with f2 two variants (`Direct Drive Standard`, `Direct Drive High Flow`) | effective vector `210,200,200` |
| `filament_wipe []` / `[""]` in either file | empty list becomes default `0` for that slot and slices |
| `filament_retract_when_changing_layer []` / `[""]` | default `0` |
| `volumetric_speed_coefficients []` | default `[""]` once per slot |
| `filament_z_hop_types []` in f2 | default `Slope Lift` |
| `adaptive_pressure_advance_model []` in f2 | default `0,0,0\n0,0,0` |
| Same loaded files with a saved project and `--export-settings` | exported settings/`different_settings_to_system` equal Native |
| One loaded filament file on a one-filament saved project (`x1c-stock --load-settings machine;process --load-filaments pla --slice 0`): `nozzle_temperature` / `nozzle_temperature_initial_layer` `[""]` or `[]` | original uses default 200, Ares otherwise keeps project 220 |
| Same single-file case: `additional_cooling_fan_speed`, `during_print_exhaust_fan_speed`, `complete_print_exhaust_fan_speed` | defaults 0 / 60 / 80 (Ares otherwise keeps 70) |
| Same single-file case: `filament_wipe`, `filament_retract_when_changing_layer` `[""]` or `[]` | original slices with default 0; Ares otherwise refuses “must not be empty” |
| Non-variant filament option empty list (`filament_colour []`, etc.) | still rejected/aborted as before |

## Decision

An empty list of any `filament_options_with_variant` key in a loaded filament file counts
as the registered `PrintConfigDef` default value, repeated once per variant of that file.
Ares materializes that default at the loaded-filament-file admission boundary before the
preset or dense/sparse slot merge, so direct STL, saved 3MF (including one loaded file on a
one-filament project), three-file and exported settings routes see the same value. The
Native undefined read itself is not ported.
Non-variant empty lists and embedded 3MF empty vectors keep their existing behavior.

Included: default materialization for loaded filament files, per-variant count from
`filament_extruder_variant` (one when absent). Deferred: no other loader path changes;
non-variant `set_at` empty-source refusal remains.
