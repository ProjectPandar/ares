# Empty first layer in a saved project

In OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`),
`Print::process` calls `GCode::collect_layers_to_print` before export
(`src/libslic3r/Print.cpp:3662`). The object overload throws `SlicingError`
when the first combined layer has no extrusions and the belt exemption is
off (`src/libslic3r/GCode.cpp:2383–2401`). The print overload collects every
such error in print object order and throws `SlicingErrors` at the end
(`:2492–2526`).

## Core and CLI

Keep the existing object, support and raft checks in
`crates/ares-core/src/project_slice/gcode_emit/layers/schedule.rs`. Replace
the early `InvalidInput` return with a distinct aggregate in `slice_error.rs`.
Use the source model name for each failing print object. As in
`Print::slicing_errors_message` (`Print.cpp:1955–1970`), prefix the diagnostic
with the name, a colon and a space only for nonempty names. Join lines with LF and retain
repeated names. Preserve the plate ID and process settings for the report.

Map this error in `crates/ares-cli/src/failure/mapping.rs` to
`CLI_SLICING_ERROR`, −100 (`src/libslic3r/Utils.hpp:92`). The CLI writes the
joined message to stderr with a final LF and uses the same message without
that LF for `error_string` (`src/OrcaSlicer.cpp:7274–7279`). The existing
failure writer supplies stdout and returns −100, observed as 156 on Linux
(`:486–494,8609`). Leave generic slicing exceptions (`:7280–7285`), later
empty-layer warnings, missing layers, belt handling and log files unchanged.

## Native comparison

Resave `drop-lifted.3mf`, `printable-auto-drop-floating-one.3mf` and
`printable-auto-drop-floating-two.3mf` from `tests/parity/planar-cut/` with
Native `--export-3mf`. Give both CLIs each resave with `--slice 1` and
`--slice 0`. Compare exit status and the bytes of both streams. The first two
inputs produce one diagnostic each. The third produces two.

For each run the output directory contains only `result.json`. Compare all
stable bytes, including plate 1, the process settings, empty warnings and
the absence of `sliced_plates` (`OrcaSlicer.cpp:535–580,6928–6932,7273–7279`).
Check the two timing fields as unsigned integers. `prepare_time` measures
elapsed time (`:6294`). Native leaves `export_time` uninitialized on this
exit (`:258–259,1387,8127`), so its value has no portable meaning.
