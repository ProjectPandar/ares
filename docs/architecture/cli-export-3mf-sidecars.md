# Direct STL `--export-3mf` startup log and success report

## Source and destination

In OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`),
`CLI::run` configures the log and emits the version warning before loading the
model or dispatching export (`src/OrcaSlicer.cpp:1524–1538,6423–6426,7340–7371`).
After successful export it calls `record_exit_reson` on the common success
path (`src/OrcaSlicer.cpp:8081–8086,8126–8137`). The Linux serializer writes
`result.json` in `--outputdir` or the working directory, not beside an
arbitrary archive path (`src/OrcaSlicer.cpp:535–586`).

The Ares boundary is the top-level `--export-3mf` dispatch in
`crates/ares-cli/src/main.rs` and the single-STL branch of `export_3mf.rs`.
Use the existing `DiagnosticLog` and Linux `ResultJson` serializer. Keep report
I/O out of the core archive writer. Use the sliced plate and its effective
settings for the report rather than parsing them back from the ZIP payload.

## Included

- For direct export of a single STL, sliced or unsliced, apply the existing
  [startup warning rules](cli-startup-version-warning.md). Emit exactly the
  version record `cli mode, Current OrcaSlicer Version 2.5.0` with a newline
  before model I/O when admitted. `--debug 2` admits it, and `--debug 0` does
  not create a log. Use the explicit `--logfile` or the existing default file.
- After the archive is written successfully, emit the Linux success report
  independently of verbosity. With no slice, the selector and slice settings
  remain zero and `sliced_plates` is absent. For the sliced witness, the
  report has the action selector, effective layer height, wall loops, sparse
  infill density and the completed plate entry. Upstream sets these in
  `src/OrcaSlicer.cpp:6441–6446,6924–6933,7180,7259–7274`. Retain the existing
  strict flag, warning representation, and zero elapsed-time convention.
  Honor `--outputdir` where the export route already supports it.
- Keep archive contents, status and stdout/stderr unchanged. Do not write a
  loose plate G-code file on this route.

## Deferred

Later Native log records, failure-report changes, additional flag combinations,
saved-project and arranged multi-STL report variants, and archive serialization
changes. Do not extend this slice to the `ares slice` subcommand.

## E2E

Use the synthetic 10 mm cube and partial machine preset from the direct STL
export tests. Use identical argv on Ares and both Native v2.5.0 lanes:

```text
--debug 0 --logfile run.log --export-3mf export.3mf model.stl
--debug 2 --logfile run.log --export-3mf export.3mf model.stl
--debug 2 --logfile run.log --load-settings machine.json --slice 1 --export-3mf export.3mf model.stl
```

Require exit `0`, empty stdout and stderr, and no loose G-code. Compare the
success `result.json` for all three commands with only the existing elapsed-time
normalization. At level 2 compare the complete first log record, including its
newline. At level 0 require no log. Compare the resulting archives using the
existing unsliced and sliced archive comparators, without adding masks for
either sidecar.
