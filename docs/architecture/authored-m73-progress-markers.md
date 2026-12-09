# Reserved M73 progress markers

## Upstream behavior

OrcaSlicer v2.5.0 `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19` writes
`;_GP_FIRST_LINE_M73_PLACEHOLDER` and `;_GP_LAST_LINE_M73_PLACEHOLDER`
into the unfinished export (`src/libslic3r/GCode.cpp:4369,4905`).
`src/libslic3r/GCode/GCodeProcessor.cpp:1211–1219,1270–1298` replaces
those reserved comment lines with the generated first and last progress
records. `disable_m73` suppresses the generated records; it does not drop
or rewrite ordinary `M73` commands in a custom template. The progress
state at `:1250–1259,1463–1472` does not restart at an authored command.

Ares currently uses `M73 P0 R0` and `M73 P100 R0` as internal markers.
An authored `M73 P0 R0` can therefore be replaced by the job's initial
estimate, resetting progress deduplication, or removed when automatic
progress is disabled. An authored `M73 P100 R0` is also removed when
progress is disabled.

## Port boundary

Have `gcode_emit/machine.rs` and `gcode_emit/orchestration.rs` emit the
upstream reserved comment lines in place of literal commands. In
`gcode_emit/processor.rs` and `processor/export_stream.rs`, use exact
whole-line matches on the reserved comments for the initial progress
boundary and replacement of both generated records. Do not look for
either command spelling as an alternate marker. Keep the existing
progress calculations, stop-time emission, and line mapping for the
generated records. Leave authored `M73` commands on the ordinary export
path regardless of the progress setting. Snapshot placement, tower
emission and estimate math do not change.

The standalone processor consumes the same marker format. Its replay
adapter, which reconstructs the unfinished input from a Native export,
uses the reserved first marker instead of a literal command when it
requests regeneration of the initial progress record.

## Parity cases

Derive the cases from the saved H2C three-cube project with the active
Type1 tower and the stock smooth snapshot template. For authored cases,
add one literal command inside the snapshot on layer 2. Check that
Native executed the snapshot and preserved the authored line. Compare
the entire ordered Native and Ares CLI G-code using the unchanged
comparator, including progress lines and timing metadata.

| Authored command | Automatic progress | Before | After |
| --- | --- | --- | --- |
| None | On | Pass | Pass |
| `M73 P0 R1` | On | Pass | Pass |
| `M73 P0 R1` | Off | Pass | Pass |
| `M73 P0 R0` | On | Fail: rewritten | Pass |
| `M73 P0 R0` | Off | Fail: removed | Pass |
| `M73 P100 R0` | On | Pass | Pass |
| `M73 P100 R0` | Off | Fail: removed | Pass |
