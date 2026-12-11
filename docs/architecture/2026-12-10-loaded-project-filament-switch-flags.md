# Opening a project clears its saved Filament Track Switch flags

Citations refer to OrcaSlicer 2.5.0 (`40ecc66f7`).

## Problem

A project saved while a ready Filament Track Switch is connected stores
`has_filament_switcher = 1` and `enable_filament_dynamic_map = 1`. When the GUI opens that
project it clears both flags. The browser keeps the stored values instead:

- on a two-head H2C plate it rejects the slice ("unsupported automatic filament grouping
  context");
- elsewhere it prints `; has_filament_switcher = 1` where the GUI prints 0.

## Upstream behavior

- **Saving writes the flags.** `Sidebar::priv::sync_extruder_list` (Plater.cpp:2339) copies the
  live switch state into the project config (2509-2514). Both bools become
  `is_fila_switch_ready()`, which is true only when the connected printer matches the
  selected one, is online, and has the switch installed and ready (2240-2253). Both keys are
  project options (PresetBundle.cpp:155-158). Save project takes `full_config_secure()`
  (Plater.cpp:20493), which applies `project_config` (PresetBundle.cpp:5470-5472, 5542), and
  writes it to `Metadata/project_settings.config` (Plater.cpp:20638, 20706;
  bbs_3mf.cpp:8199-8204).
- **Opening clears them.** After `load_config_model` the plater runs
  `sync_loaded_project_filament_config` (Plater.cpp:9755, 18239). Its last step (8952-8958)
  sets both bools of the project config to false, so that only live device sync can set
  them again.
  - `load_config_file_config` already drops `enable_filament_dynamic_map` from the imported
    config (PresetBundle.cpp:6176-6178), so the stored dynamic-map value never reaches the
    GUI.
- **The Native CLI matches.** It sets both flags to false unless the command line names them
  (OrcaSlicer.cpp:1344-1350).

Native trace on runtime copies of `tests/parity/bbl-type1-tower/` fixtures, with only
`has_filament_switcher` changed:

- the CLI G-code is identical for 1 and 0 in the Official and Seeded lanes;
- the GUI preset-selection probe's `full_fff_config` after opening the copy with 1 holds 0 for
  both flags;
- the GUI-semantics references (the CLI slice with the GUI's selected-preset lines) are
  identical for 1 and 0, apart from the `(<file>.3mf)` preset-name suffix when the file names
  differ.

## Ares boundary

`crates/ares-core/src/profiles/project_selection.rs`, `refresh`. It already ports the
multi-colour step of `sync_loaded_project_filament_config` (8927-8937). It now also writes
`has_filament_switcher` and `enable_filament_dynamic_map` as false in the config it returns.

`refresh` serves the plater import (`select_imported_project_presets`) and the `Always`
project-derived selection, both plater semantics. The CLI's own project policy does not run
it.

## Included

- Both flags read false after a project opens, whatever the project stored.

## Deferred

- The other steps of `sync_loaded_project_filament_config`:
  - the resize of `filament_map`, `filament_nozzle_map` and `filament_volume_map`
    (8905-8926), covered by `2026-12-10-loaded-project-filament-maps.md`;
  - the `filament_colour_type` fill (8939-8949), already ported in
    `project_selection/project_options.rs`.
- Live device sync (Plater.cpp:2509-2514): the browser has no connected printer.
- The CLI's default (OrcaSlicer.cpp:1344-1350) on the CLI's own project policy.
- A separate geometry gap: `h2c-0.6-two-heads` differs from Native in wipe-tower travel even
  with the flags off.

## Failure modes and how each is ruled out

1. **The stored flag still reaches the G-code config lines.** The right-tpu test compares the
   whole G-code, config lines included, with Native.
2. **The stored flag still reaches the slicing decisions** (the filament grouping guard, the
   Type1 tower). The two-heads tests slice a project saved with each flag on, and require it
   to equal the same project saved with both off.
3. **The two-heads equality hides a GUI difference between on and off.** The tests read the
   GUI probe's `full_fff_config` for each edited copy and require both flags to be 0, so the
   GUI's opened state for "on" is its state for "off".
4. **The fix also changes the CLI's own policy.** It lives in `refresh`, which that policy
   does not run.

## Tests

In `web/e2e/firstRunProjectOpen.spec.ts`, the first-run browser with only Custom installed.
Inputs are copies of tracked fixtures made at run time, with only the flag edited, in the
state the save path above writes. Nothing is committed.

- `h2c-0.8-right-tpu` saved with `has_filament_switcher = 1`: the whole G-code equals the
  Custom-only Native slice in both lanes. The comparison is the same as the file's other
  cases: the held filament lines are compared with the GUI's `full_fff_config`, and the rest
  with Native.
- `h2c-0.6-two-heads` saved with `has_filament_switcher = 1`, and separately with
  `enable_filament_dynamic_map = 1`: the browser's G-code equals its own slice of the copy
  with both flags 0. The GUI references above are equal for on and off, which is the basis
  for this.
