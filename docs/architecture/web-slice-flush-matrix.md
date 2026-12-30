# Session slices use the project's flushing matrix

## Upstream behavior

At OrcaSlicer 2.5.5 a plater slice never rebuilds `flush_volumes_matrix`:

- `PresetBundle.cpp:5762-5766` `full_config` delegates FFF to `full_fff_config`;
  `PresetBundle.cpp:5833-5841` starts from defaults and applies the edited print,
  filament and printer presets and `project_config`, including the stored
  matrix.
- `Plater.cpp:11441-11481` `Plater::priv::update_background_process` passes
  `preset_bundle->full_config(...)` to `BackgroundSlicingProcess::apply`.
- `BackgroundSlicingProcess.cpp:749-756` overlays the plate config and calls
  `Print::apply`; `BackgroundSlicingProcess.cpp:223-306` `process_fff` calls
  `m_print->process()` and exports the G-code without touching the matrix.
- The matrix changes only on sidebar edits:
  `Tab.cpp:2604-2609` gates the flow-switch recalculation on
  `auto_calculate_flush == "all"`; `Plater.cpp:6469-6478` handles colour/support
  edits, `Plater.cpp:13077-13079` and `13178-13180` filament preset/printer
  edits, all through `auto_calc_flushing_volumes` (`Plater.cpp:7004-7042`).

## Browser behavior

`PreparationContext::capture` in `project_slice/source/load.rs:172` and `:198`
feeds the CLI flush preparation (`options/flush_matrix/preparation.rs` and
`prepared_source` in `project/effective_config.rs`) into session slices. It
recomputes the matrix when nozzle volume types, palette size or nozzle count
differ from the captured context. The session instead slices with the
project's stored matrix (including session slot edits); the sidebar autos and
the command-line slice path are the only writers.

The session path is recognized by `validation.cli == false` in
`project_slice/state.rs`: `resolve_bounded_project_config` resolves the
existing project without `flush_matrix::prepare`, and `apply_plate` only
passes the prepared CLI source when `validation.cli` is true. The same
condition keeps the wipe-tower fit preparation on the CLI path.

## Other inputs of `flush_matrix::prepare` in the browser

| Input | Window slice | Ares before | Ares after |
| --- | --- | --- | --- |
| Palette grown (more filaments) | Uses the stored project matrix; the project loader may have grown the palette, not the slicer | `prepare_palette` marks `grown`, `rebuild_matrix` recomputes the matrix | Session resolution keeps the project matrix |
| `colour_override` (CLI `--filament-colour`) | Slices with project colours and matrix; sidebar colour edits call `auto_calc_flushing_volumes` only when `auto_calculate_flush != disabled` (`Plater.cpp:6473-6474`) | Override sets `context.colour_override`, `rebuild_matrix` recomputes | Session resolution ignores the CLI override preparation |
| Changed nozzle count | Slices with the project matrix; GUI nozzle-count changes resize the project matrix in `Plater.cpp:21820-21860` on the UI action, not at slice time | `current_nozzle_count != new_nozzle_count` rebuilds the matrix in the slice preparation | Session resolution keeps the project matrix |
