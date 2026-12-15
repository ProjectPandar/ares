# Stop a saved 3MF export when the selected plate fails

For `--slice 1 --export-3mf out.3mf saved.3mf`, a failed import or slice
must leave the archive untouched. With `--outputdir out`, the same checks
run before the CLI publishes `out/plate_1.gcode`.

## Native order

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) passes the
selector to the reader before processing presets (`src/OrcaSlicer.cpp:1573–1575,1758`).
`src/libslic3r/Format/bbs_3mf.cpp:2203–2222,2503–2516` filters the model
by plate. An empty selection throws in `Model.cpp:500–501`. The CLI reports
−6 with plate 0 and the input path on stderr (`OrcaSlicer.cpp:1999–2002`).

The action loop records the export path and processes the selected plate
(`OrcaSlicer.cpp:6297,6423–6445,6522–6531`). Print volume and nozzle map
checks precede the three report settings and `Print::validate`
(`:6558–6574,6820–6835,6927–6932,6986–7052`). `Print::process` runs before
CLI warning handling. `Print.cpp:3946–3963` checks for conflicting paths
unless `--no-check` is set. The CLI stops on a conflict with −101 before
recording any warnings or completing a plate (`OrcaSlicer.cpp:7114–7138`).

`GCode.cpp:2454–2467` reports intermediate empty layers. The CLI walks
warnings in order, retaining noncritical entries. Under `--strict` the first
noncritical entry stops the slice. Critical empty layers and G-code overlap
stop it unless `--no-check` is set. Either warning stop records −100 and a
plate with the offending message and zero triangles (`OrcaSlicer.cpp:7141–7180`).
An exception during G-code generation retains earlier noncritical entries.
The exception handlers use the named aggregate for `SlicingErrors` and the
generic slicing reason for other exceptions (`:7193,7273–7285`). Only a
completed slice reaches the archive writer (`:7340–7345,8081–8086,8400–8411`).

## Rust boundary

Use the loaded project's existing selected-import check in
`ares-core/src/project/export/sliced/selection.rs`, including an empty
first plate in a multi-plate file. For a single saved plate with embedded
presets, let `ares-cli/src/export_3mf/saved.rs` keep the current `SlicedPlate`
across failure and enable the direct CLI checks in `SlicerContext`.
`project_slice/gcode_emit/orchestration.rs` checks conflicts and warnings
before emitting G-code. Reuse the CLI's typed slice failure mapping, upward
machine list and warning prefix. Only a successful result enters the
completed list. Both output modes use one slice and one package writer.

Leave other selectors, multi-plate execution, preset replacement and refresh,
minimum saves, plain inputs, STL and archive write errors unchanged.

## Verification

In both Native modes resave each tracked source with `--export-3mf`, then
run both CLIs against the same bytes. Compare exit, stdout, stderr, product
file names and the full Linux report except elapsed values. Exercise empty
imports, volume and mapping failures, validation, processing exceptions,
conflicts, ordered warnings and custom G-code failures. Check `--strict`,
`--no-check` and output-directory behavior, including successful publication.
Exclude diagnostic logs and temporary backup files from the comparison.
