# `--min-save` without a sliced 3MF export

`--min-save` is an independent top-level CLI option. Native reads it from the
parsed configuration outside the action conditions (`OrcaSlicer.cpp:1589-1591`)
and consumes it only when the sliced 3MF publisher runs (`OrcaSlicer.cpp:8081-8086`,
`:8402-8403`), where it adds `SaveStrategy::SkipModel`. It does not imply
`--export-3mf`; a slice without an archive export ignores it and still writes
loose G-code and the success report.

## Upstream and Ares boundary

`libslic3r/PrintConfig.cpp:12823-12827` defines `min_save` as a `coBool` with no
CLI restriction. The CLI parser form in `crates/ares-cli/src/args.rs:188`
currently declares `requires = "export_3mf"`, so the parser rejects
`--min-save` whenever no archive is requested. The rest of the Ares pipeline
already limits the flag to archive publication: `crates/ares-cli/src/cli_info.rs:70-86`
only enters `export_3mf::run_direct` when `--export-3mf` is present, and
`crates/ares-cli/src/export_3mf.rs:49,108` validates `--min-save` support only on
that route.

## Change and verification

Remove the parser-level `requires = "export_3mf"` constraint on
`DirectSliceArgs::min_save` and keep the existing archive validation on the
`--export-3mf` route unchanged. The top-level saved-project slice
`--slice 1 --outputdir out --min-save` must exit 0, write `00000.log`,
`out/plate_1.gcode` and `out/result.json`, and match Native on stdout, stderr,
normalized G-code and the timing-normalized success report. The existing sliced
archive cases remain the coverage for `--min-save` combined with `--export-3mf`.
