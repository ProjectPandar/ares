# CLI loaded presets: embedded-count, machine-switch, and flush-matrix exits

This slice keeps the CLI `--load-settings` / `--load-filaments` application
order cited to OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).
It does not add a new pipeline: `OrcaSlicer.cpp:2289-2353` loads supplied
machine/process presets independently; `:1893,2528-2529` fixes the logical
filament count; `:3009-3053,3445-3482` handles a BBL machine switch; and
`:3849-4023` prepares the flush matrix before export and slicing.

| Group | Native decision | Native exit |
| --- | --- | --- |
| a. machine or machine+process without filaments | `:2289-2327` machine arm, `:2330-2353` process arm, `:2528-2529` count; no embedded-name refusal. Incompatible retained process reaches `:3000-3003`. | 0; process-only incompatible `CLI_PROCESS_NOT_COMPATIBLE` (`-17` -> POSIX 239) |
| b. selection above embedded filament count | `:1893` embedded count stays `M`; `:2528-2529` grows only from zero; a selection above `M` reads `old_variant_counts` past its `M` entries (`:3513-3514,3638`) and is refused by ARD-0123 with `LoadedFilamentsExceedProject`; `:3929-3933` rejects a support/palette mismatch during a rebuild (`:3866`). | exit 1 `loaded filament selection has N slots...`; zero-embedded projects adopt the loaded count and exit 0 |
| c. BBL machine switch with project-embedded process | `:3009-3053` creates the `(auto)` project preset; `:3445-3466` detects extruder/variant change; `:3473-3481` loads `profiles/BBL/process_full/<default_print_profile>.json`. | `load_config_file` missing file -> `CLI_FILE_NOTFOUND` (`-3` -> 253), stderr `operator(): can not find setting file: <path>`; empty default name -> -5. The 2.5.0 resources have no `process_full` folder, so the lookup always reaches the missing-file path. |
| flush matrix | `:3849-3866` rebuilds on palette growth, colour override, absent matrix, nozzle-count change or volume-type change; `:3944-3949` resizes matrix/multiplier; `:3929-3933` support/palette mismatch; `GCode.cpp:8281-8297` scales only matching dimensions. | 0 when rebuilt; `-5` (251) on mismatch; `-100` (156) on slicing size error |
| saved machine switch (`saved`/`bbl mach`) | `:2972-2976` switch, `:3445-3482` default process lookup skipped when counts agree; `:3009-3053` archive adds `process_settings_1.config` only on BBL switch. | 0; Ares still omits the embedded process member that `:3009-3053` adds |

A selection above the embedded count has no defined Native result. The tables
`old_start_indice` and `old_variant_counts` have one entry per embedded filament
(`:3513-3514`), and the second loaded filament of a one-filament project reads
`old_variant_counts[1]` (`:3638`). `--load-filaments F;F --export-settings` on
`cantilever-with-gap.3mf` with X1C presets wrote 21842 entries into every
per-variant list with address space randomisation off, and 23228, 23567, 24264,
25606, 25667 and 22632 entries in six runs with it on.

Rust changes:

- `profiles/composition.rs`, `profiles/load_settings.rs`: `for_project_without_filaments`
  only rejects empty machine/process names, and embedded filament presence is
  decided by the `three_mf` count. Loading more filaments than an embedded
  project carries uses the `LoadedFilamentsExceedProject` refusal
  (ARD-0123) for every command, including `--uptodate`; zero embedded
  filaments adopt the loaded count.
- `project/domain/profile_input/three_mf.rs`, `overlay.rs`, `overlay/variant.rs`:
  dropped the "project embeds no filament selection" refusal but keeps the
  `LoadedFilamentsExceedProject` refusal (ARD-0123) and the
  "settings without filament files require ..." message removal; the logical
  count stays the embedded `filament_settings_id` count (`:1893`) or loaded
  count when that is zero (`:2528-2529`), handed to flush palette preparation. Variant defaults come from the registered option
  without silent fallback; a short present value follows `Config.hpp:687-712`
  (repeat its own first element; leave the embedded slot untouched when the
  loaded filament lacks the key).
- `three_mf.rs`, `slice_error.rs`, `failure/mapping.rs`,
  CLI routes: machine switch evaluates the `:3466` count predicate, builds
  the process_full path under the running program's installed-resources root,
  carries that path and the saved upward-compatible machine list (`:3005`
  runs before the `:3473-3481` lookup) in the error, and reports missing files
  as `-3` with Native stderr and `upward_compatible_machine`.
- `export_3mf/saved.rs`: the general saved-slice path carries `no_check` and
  warning admission, then routes `SlicingWarningsRejected` through
  `check_direct` (`OrcaSlicer.cpp:7151-7172`) so critical empty-layer warnings
  exit `-100` with the Native result report.
- `options/flush_matrix/preparation.rs`, `project/settings_export.rs`:
  `--export-settings`/`--export-3mf` run preparation unconditionally; the
  same-nozzle short-type guard keeps the scalar volume-type refusal while a
  nozzle-count change rebuilds with the clamped selector. Export preset-stage
  errors route through the CLI error mapping (`-5`), and palette growth keeps
  the embedded logical filament count when loaded slots exceeded it.
- `recenter.rs`: larger-bed frame compatibility is the rectangle-at-origin
  check, not old/new belt-flag equality, so a machine load clears a saved belt
  flag and still shifts the per-plate wipe-tower anchors (`:4634-4690`).
