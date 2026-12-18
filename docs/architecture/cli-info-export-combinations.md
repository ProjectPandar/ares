# `--info` and export action combinations

Native reads `info` (`PrintConfig.cpp:12857-12861`), `export_settings`
(`:12882-12886`), `export_3mf` (`:12734-12738`), and the STL export actions as
independent CLI actions. The action loop (`OrcaSlicer.cpp:6297-6460`) executes
them in argv order; `--info` prints each loaded model's `ModelObject::print_info`
text (`:6335-6340`, `Model.cpp:2564-2603`). No upstream check rejects `--info`
combined with `--export-3mf`, `--export-stl`, or `--export-settings FILE`. The
only `--info` conflict is the stdout guard for `--export-settings -`
(`OrcaSlicer.cpp:1453-1466`), which reports `Invalid parameters to the slicer.`
(-2, exit 254) in the output directory.

## Upstream behavior

- `--info` runs as an action and does not terminate the run: later actions in
  argv order, slicing, and deferred exports still execute.
- `--export-3mf` sets the export flag and destination in the action loop
  (`OrcaSlicer.cpp:6423-6425`), then exports after the loop
  (`:7355-7370`, `:8061-8087`). The export path is
  `outputdir + "/" + export_3mf_file` when `--outputdir` is set. The model info
  is printed before the export attempt, including when the export later fails
  with `CLI_EXPORT_3MF_ERROR` (-13, exit 243).
- `--export-stl` / `--export-stls` execute in the action loop (`:6398-6412`);
  with `--info`, both the info text on stdout and the STL export/report occur.
- `--export-settings FILE` writes the settings file and still runs `--info`.
- `--export-settings -` conflicts with `--info`: stderr is
  `--export-settings - cannot be combined with --info\n`, the process exits
  254, and the result report is written under `--outputdir` (or cwd when no
  output directory is given). No model info is printed before the refusal.

## Ares boundary

`crates/ares-cli/src/cli_info.rs` `deferred_combination` rejects every
`--info` plus export combination with an Ares-only message before dispatch,
and passes the bare output directory to `CliFailure::invalid_parameters`.
`main.rs` intercepts top-level `--export-stl` / `--export-stls` before
`cli_info::dispatch_none`, so `--info` is silently dropped on that route.
`cli_info::dispatch_none` sends any `--info` without `--slice` to the
info-only route before the export routes, ignoring `--export-settings`.
`export_3mf::run_direct`, `export_stl::run_direct`, and
`settings_export::run` already produce Native-matching files, reports and
exit codes for plain exports; they do not know about `--info`.

## Change and verification

1. Extract the `--info` text loading and preset/technology checks so a
   combination can print the info text to stdout without writing the
   info-only success report; keep the standalone info-only report unchanged.
2. In dispatch, print `--info` first for unsliced export combinations, clear
   the info flag, and delegate to the existing `--export-3mf`,
   `--export-stl`/`--export-stls`, or `--export-settings` route so the export
   route owns the success/failure report, stderr, and exit code. This includes
   the `--export-3mf` failure path so stdout contains the info text followed by
   the export error line.
3. Replace the broad `--info` refusal with the upstream
   `--export-settings -` conflict for `--info`, using the Native message and
   the joined `outputdir/result.json` report path.
4. Keep `--info` with `--slice` on its existing ordered route, and keep the
   standalone saved-project `--info` upward-compatible report as a separate
   slice.

Verification compares Native and Ares stdout, stderr, exit code, file
inventory, result reports, settings output, and exported archive members for
`--info` with `--export-3mf` (both orders, pre-created output directory, no
output directory, missing output directory), `--info --export-stl`,
`--info --export-settings FILE`, and `--info --export-settings -`. Diagnostic
`.log` files are excluded from file inventories because existing CLI parity
tests ignore that channel (`cli_help.rs`, `cli_top_level_slice_actions.rs`).
The standalone saved-project `--info` report's upward-compatible machine list
and the diagnostic log channel remain deferred.
