# Export legacy extruder normalization

## Upstream boundary

`DynamicPrintConfig::normalize_fdm` (`PrintConfig.cpp:10348–10423`) starts with the legacy
global extruder branch (10350–10374): when an `extruder` option is present it is erased, and
when its value is non-zero, each feature filament selector
(`sparse_infill_filament_id`, `outer_wall_filament_id`, `inner_wall_filament_id`,
`internal_solid_filament_id`, `top_surface_filament_id`, `bottom_surface_filament_id`) that
is absent or `0` receives the extruder value. Support filament keys are deliberately not
propagated to (comment at `PrintConfig.cpp:10363–10373`).

The export route reaches this branch through the monolith's default argument
(`used_filaments = 0`, `PrintConfig.hpp:933`): `OrcaSlicer.cpp:2260` normalizes each loaded
settings file before use, and `OrcaSlicer.cpp:4226` normalizes the print config after import,
before the FullPrintConfig defaults are applied (`OrcaSlicer.cpp:4255–4259`). The
used-filament guard only disables the prime-tower block; the extruder branch runs.

## Ares boundary

The export route operates on `ProjectSettingsRaw` in
`crates/ares-core/src/project/settings_export.rs`. Its `normalize_fdm` currently ports only
the spiral and resolution branches. The slice route's typed port already implements the
extruder branch on typed fields (`options/project_fdm_normalization/stage1.rs`); the sliced
config block additionally skips the legacy key.

Included behaviour:

- Erase `extruder` from the raw map whenever the key is present, regardless of its value.
- When the erased value parses to a non-zero integer, write that value to each of the six
  selectors whose current raw value is absent or parses to `0`.
- Run before the spiral early return, matching upstream branch order, so the spread happens
  for non-spiral projects too.

Deferred behaviour:

- The prime-tower block stays out of the export route: upstream binds `used_filaments = 0`
  there, which disables it, and the slice route's evolved form belongs to
  `normalize_fdm_2` (`PrintConfig.cpp:10478–10539`).

## Verification

An export-settings comparison against the native binary mutates one project setting:
`extruder` set to `2` with all six selectors at `0`. The exported documents must be
byte-identical (selectors `2`, no `extruder` key) in both parity lanes.
