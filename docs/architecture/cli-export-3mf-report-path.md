# Failed 3MF export reports next to --outputdir

## Upstream boundary

`OrcaSlicer.cpp:7340-7405` resolves the exported 3MF path by concatenating
`outfile_dir` and the requested filename (`:7369-7371`), but every failure
writes its report through `record_exit_reson(outfile_dir, ...)`
(`:8085-8086` and the earlier refusal sites).  The report therefore always
lands at `<outputdir>/result.json` (or `result.json` without an output
directory), never beside the exported `.3mf` destination.  A destination name
containing a folder, or an absolute path, changes only the `.3mf` path (and
stderr's `Project export to ... failed` text).  `ResultJson::write` writes
beside the supplied output path, so the report and destination paths must be
passed separately.

## Ares boundary

`export_3mf.rs` resolves `output` with `archive::destination` and computes
`version_report = args.outputdir/result.json`.  Several failure paths pass the
destination (`output` or `errors::ExportErrorContext::output`) to
`CliFailure::project_export`, `import_error`, or `slice_error_to_failure`;
`FamilyFailure.output` then points at the `.3mf` destination and
`ResultJson::write` puts `result.json` in its parent folder.  All export-route
report writers use `version_report`; only stderr's destination text keeps
`output`.  This includes direct, assembled, and `--load-assemble-list`
export failures.

## Witness

`seam-gap-fill-group-key/seam20.3mf --slice 2 --export-3mf ...` fails with
`-2` before writing a 3MF.  With `--outputdir out` and export name
`nested/model.3mf` (and with an absolute export name), Native writes only
`out/result.json`; the plain `model.3mf` neighbour already worked.  `--strict`
and `--no-check` preserve the same destination and report location.
