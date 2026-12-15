# Report a sliced 3MF archive write failure

When `--slice 1 --export-3mf out.3mf saved.3mf` finishes slicing but cannot
publish `out.3mf`, keep the completed plate in the Linux `result.json`.
Report the archive failure at plate index zero. A loose G-code file already
written under `--outputdir` remains available.

## Native order

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) records the
export name in `src/OrcaSlicer.cpp` lines 6423–6425. The slice action selects
plates at 6441–6445 and 6522–6531. It records the print settings at 6927–6932,
processes warnings at 7141–7178, assigns the triangle count at 7180 and
exports G-code at 7184–7193. The successful plate enters `sliced_plates`
at 7273. Only then does the CLI collect plate data, prefix the archive name
with `outfile_dir` if set, and call `CLI::export_project` (7340–7345,
7369–7371, 8081–8082 and 8388–8405).

In `src/libslic3r/Format/bbs_3mf.cpp` lines 9723–9736, `store_bbs_3mf`
calls `_BBS_3MF_Exporter::save_model_to_file` and logs accumulated errors.
Lines 6343–6355 remove a stale `<archive>.tmp`, write the package to that
sibling and rename it into place. A missing parent or blocked staging file
fails on open (6449–6452). The exporter logs the open error before the
accumulated filename detail (820–824). A directory at the final name
causes a rename error and removal of the staged package. Lines 6455–6466
also remove incomplete output after the writer has opened it.

`OrcaSlicer.cpp` lines 8409–8411 print `Project export to <path> failed`
with a newline on stderr. Lines 8084–8086 record `CLI_EXPORT_3MF_ERROR`
(−13, Linux exit 243) and `Failed exporting 3mf files.` using the existing
slice information. `record_exit_reson` (535–580) writes `result.json` in
`--outputdir` or the working directory, even for an archive name containing
subdirectories. The report keeps settings, completed plates, machine lists,
warnings and strict mode. Lines 486–494 print the signed code and exit.

## Rust boundary

Replace the direct final write for sliced packages in
`crates/ares-cli/src/export_3mf.rs`. The CLI stages the bytes returned by
`ares-core`, reports writer diagnostics through `DiagnosticLog` and uses
the existing report path and completed plate data for `CliFailure`.
Keep the single-plate STL and plain 3MF data alongside the saved-project
report path. Leave package construction, earlier slice failures, loose
G-code writes, unsliced archive export and STL file export unchanged.
Graphics initialization messages and additional metadata for arranged
multi-input STL exports are outside this change.

## Verification

Exercise both Native modes with tracked inputs and fresh Native saves.
Use separate working directories with identical destination obstacles.
Compare status, streams, report location and bytes except elapsed values,
writer error lines and product inventory. Check that a nonempty staging
directory survives, that failed renames leave no temporary file and that
the loose plate survives a later archive error. Include a warning, upward
machines, strict mode, selector zero, STL and plain 3MF inputs.
