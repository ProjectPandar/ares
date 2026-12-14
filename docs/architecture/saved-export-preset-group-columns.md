# Preset-group columns on the saved unsliced export route

## Boundary

Upstream, in the CLI compose over the loaded project config
(`OrcaSlicer.cpp:3196-3205`): after the retained machine/process preset
fill calls, the two preset-group columns are created unconditionally —
`option("different_settings_to_system", true)` and
`option("inherits_group", true)` — and resized to
`filament_count + 2` empty strings (process column, one per filament,
machine column). The resize preserves entries already present; a
project that stores neither column still gets both, at that length, in
the map `export_project` later writes.

Ares destination: the shared port already exists as
`complete_preset_groups` (`project/export/project_settings.rs`, citing
`:3202-3206`), used by the load-settings and STL export routes. The
saved route's writer (`export_saved`) never calls it: composition
materializes `different_settings_to_system`, but a stored-absent
`inherits_group` stays absent in the written settings where Native
writes the empty column. The slice calls the existing port on the saved
route with the loaded filament count (`cli_filament_count`, the
`filament_settings_id` length — the same count the other routes pass).

## Included

- Creation of both preset-group columns on the saved unsliced export
  route when absent, sized loaded-filament-count + 2.
- Witness (stored columns absent, two filaments, single nozzle — the
  saved route's nozzle-count refusal is a separate slice): Native writes
  `["", "", "", ""]` for both columns —
  `tests/parity/undo-extruder-above-count/x1c-cube-extruder-3-of-2.3mf`;
  whole `project_settings.config` equal to Native after the slice. (A
  multi-nozzle corpus input with the same stored shape joins the
  witnesses when that refusal lands.)

## Deferred

- Resizing a present-but-wrong-length stored column (upstream `resize`
  pads and truncates). No corpus witness reaches the saved route with
  such a vector today: every present stored column already sits at
  filament-count + 2, which is why present-column projects compare
  equal now. The shared port's insert-if-absent shape is unchanged for
  the other routes.
- The single-nozzle refusal on this route (separate slice).

## Verification

Native-resaved corpus inputs, plain `--export-3mf` on both binaries, both
parity lanes, comparing `Metadata/project_settings.config`:

- the witness above: whole settings equal to Native;
- guards (zero pass-to-fail against the base): the filament-layout,
  system-fill and spiral cohorts on this route.
