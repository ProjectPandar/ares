# Raw CLI validation records

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`)
checks the message from `Print::validate` before slicing each plate.
Source references below are relative to `src/`.

## Message and destination

`OrcaSlicer.cpp:7009–7040` emits an error record for each validation
refusal. It prefixes the validation string with `got error when validate: `.
The error type selects the return code for generic, bed, temperature,
sequential and layered failures. A layer-height error accepted under
`--no-check` follows the warning path instead.

Preserve the full validation string. The exclusion message already ends
with LF (`libslic3r/Print.cpp:1625–1632`), while the relative extrusion
message has no final LF (`libslic3r/Print.cpp:2764–2766`). The file sink
adds one LF in either case. The default level and level 1 write errors,
level 0 suppresses them and `--logfile` redirects them
(`libslic3r/PrintConfig.cpp:13160–13171`, `libslic3r/utils.cpp:158–200`,
`OrcaSlicer.cpp:1524–1538`).

## Rust boundary and live checks

In `ares-cli/src/direct_stl/plates.rs::slice_failure`, pass the message
from the validation variants of `ares_core::SliceError` to the existing
`DiagnosticLog::error`. Keep the validation decisions in
`ares-core/src/print/validate` and retain the earlier path-conflict,
volume and triangle handlers. Leave saved projects, slicing exceptions,
warnings, stderr and report selection unchanged, including the separate
report detail behavior under `--no-check`.

Compare live raw slices with stock Kobra 3 profiles and with CLI defaults.
Check both streams, status, output inventory, report bytes excluding
elapsed values and exact log bytes. Verify suppression leaves no file and
redirection leaves no default file.
