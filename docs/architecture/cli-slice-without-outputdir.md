# Slice a saved project without exporting G-code

Upstream baseline: OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).

## Upstream behavior

`CLI::setup` reads the options and positional inputs, resolves relative inputs
against the invocation directory, registers the supplied actions, and fills
omitted option defaults (`src/OrcaSlicer.cpp:8203–8234`;
`src/libslic3r/Config.cpp:1784–1808,1843–1855`). `--slice` is an integer plate
selector (`src/libslic3r/PrintConfig.cpp:12780–12785`); `outputdir` defaults to
an empty string (`:13147–13151`), which `CLI::run` reads at `OrcaSlicer.cpp:1372`.
`--slice` does not require an export action or a destination.

When `outfile_dir` is empty, `CLI::run` exports internally to
`PartPlate::get_tmp_gcode_path()` instead of writing `plate_N.gcode`
(`OrcaSlicer.cpp:7182–7193`). The temporary file lives under the model backup's
`Metadata` directory with a hidden `.<pid>.<index>.gcode` name
(`src/slic3r/GUI/PartPlate.cpp:5484–5493`). The backup is rooted in the per-user
system temporary directory (`OrcaSlicer.cpp:1335–1342`;
`src/libslic3r/utils.cpp:1559–1575`; `src/libslic3r/Model.cpp:1105–1140`).
On successful exit the CLI removes the backup and records success
(`OrcaSlicer.cpp:8121–8141`; `Model.cpp:1147–1158`). Linux writes bare
`result.json` when `outfile_dir` is empty (`OrcaSlicer.cpp:535–543,576–580`),
so it lands in the invocation directory, not next to a nested input.

## Ares destination and boundary

For a direct positional `--slice N path/to/saved.3mf` with a positive plate
number, accept omission of both `--outputdir` and `--export-3mf`.
`crates/ares-cli/src/args.rs` currently requires the `slice_destination` group;
`crates/ares-cli/src/direct_project.rs::run` assumes an output directory and
publishes the G-code to it. Let the selected-plate route complete its normal
slicing and validation without publishing G-code or a sidecar. Run the full
G-code generation and post-processing path, streamed or buffered as usual,
and discard only the output bytes; export-time failures still surface with
Native's exit codes, and no temporary files remain after the command exits.
Reuse the existing Linux slice report, directed to the invocation directory
when there is no output destination. A successfully sliced plate is still recorded in
`sliced_plates`; do not emit a synthetic success before slicing completes.

Do not change explicit `--outputdir`, including an explicitly supplied
nonexistent directory, or `--export-3mf`. Leave `--slice 0`, STL, assembly,
the `slice` subcommand, and other action combinations outside this slice.
There is no new default public G-code directory, no change to G-code generation,
and no requirement to match the internal temporary filename or layout.

## Verification

Use a synthetic saved BBL 3MF in a nested `inputs/` directory and run the
same `--slice 1 inputs/input.3mf` argv in separate working and private
temporary directories. In Official and Seeded, compare successful exits,
the exact file set in each working directory, and the whole Linux result
report against Native, allowing only the established elapsed-time
normalization. Require plate 1 in the report, no G-code or sidecar in the
working directories, no files left in either temporary directory, and an
unchanged input. Keep an explicit `--outputdir` control that produces
`out/plate_1.gcode` and `out/result.json` with `out/` precreated, and preserve
existing sliced archive coverage.

For the export-time failure, use an undefined variable in `layer_change_gcode`
and require exit 156 (`-100` in the report). Pass `--debug 0` to both engines
for this case only, as in `cli_debug_logfile::cli_debug_zero_creates_no_default_log`.
At default verbosity Orca's export exception logs to `00000.log`
(`OrcaSlicer.cpp:7282–7287`); Ares does not currently log this exception.
Leave default verbosity unchanged for the success and explicit controls.
