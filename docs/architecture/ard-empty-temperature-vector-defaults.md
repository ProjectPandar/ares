# Empty temperature-vector defaults on single-variant printers

## Scope

This decision covers empty integer-vector reads for the temperature witnesses on MK4, where filament variant materialization is not activated:

- `0311`: `--cool-plate-temp ''`; Native keeps the startup bed temperature and emits no layer-2 `M140` change.
- `1313`: `--nozzle-temperature ''`; Native emits `M104 S200 ; set nozzle temperature` at layer transition.

## Upstream boundary and UB classification

`Config.hpp:676-680` implements `ConfigOptionVector::get_at` as an index check followed by `values.front()` after an `assert(!values.empty())`. For an empty vector the assert is disabled in release builds, so Native reads an empty `std::vector` through `front()`. That is Native undefined behavior, not a portable mechanism to copy.

Discriminating measurements were run in both lanes with saved projects whose pre-override values differ from the registered defaults (three runs per lane per key; one normalized hash per key):

- `nozzle_temperature` saved `230`, registered default `200` -> empty override behaves as `200` (M104 S200 at line 1665), not `230`.
- `cool_plate_temp` saved `45`, registered default `35` -> empty override behaves as `35` (startup M140 S35, no layer-2 M140 S45), not `45`.

Both lanes and all six runs per key produced the same result, so the stable measured result is the registered config default. This is the UB-derived stable-result case: port the measured registered-default result, never the empty `front()` mechanism.

## Ares boundaries

- `project_slice/gcode_emit/machine/temperature.rs::filament_int` returns `0` when the integer vector is empty (`map_or(0, ..)`), so `nozzle_temperature` suppresses the layer-2 M104 emission on `1313`.
- `project_slice/gcode_emit/machine.rs::append_second_layer_transition` takes `temps.first().copied().unwrap_or(0)`, so an empty `cool_plate_temp` produces `M140 S0` on `0311`, different from the startup cached bed temperature.
- `project_slice/gcode_emit/machine/temperature.rs::first_layer_bed_temperature` similarly falls back to `0` for an empty first-layer bed-temperature vector.

## Decisions

- When an integer-vector temperature field is empty, use its registered config default (`OptionDefinition::default_value`) for the selected field. Apply this through the temperature readers used by startup, layer transition, and per-filament temperature queries.
- Select the registered default for the active bed type's temperature key when the bed-temperature vector is empty; keep all non-empty selection and `HighestTemp` behavior unchanged.
- Keep the fix downstream on the single-variant path; x1c multi-variant `nozzle_temperature_initial_layer` variant fill is handled separately. Preserve all CLI admission behavior and FOP rejection.
- Tests compare Ares against live Native in both lanes and do not hardcode Native output.
