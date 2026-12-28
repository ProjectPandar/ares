# CLI by-object export with no printable object

## Upstream boundary

`GCode.cpp:3640-3645` scans the sequential `ToolOrdering` results and throws
`SlicingError("No object can be printed. It may be too small.")` when
`initial_extruder_id` remains `-1`.  The export-time exception is caught by
`OrcaSlicer.cpp:7281-7284`, which writes the raw message to stderr and records
CLI code `-100` (`Failed slicing the model...`), `plate_index` 1, the numeric
print summary, and no G-code.

## Ares boundary

`crates/ares-core/src/project_slice/gcode_emit/layers.rs` already skips each
by-object phase whose `ToolOrdering.first_extruder` is `None`
(`GCode.cpp:3293-3296`).  When that removes every phase, the emitter currently
falls through to an empty schedule and returns success, writing an empty
`plate_1.gcode` and rc 0.  An empty by-object phase list must instead return
`SliceError::Slicing` (`export_started: true`) with the upstream message and
current plate selection, so the existing CLI mapping and report writer produce
the same `result.json`, stderr, exit code, and file inventory as Native.

## Witness

`tests/parity/cli-failure-reports/object-too-small.3mf` with `--slice 0`:
Native exits 156 with `No object can be printed. It may be too small.` and only
`out/result.json`; the neighbouring original
`belt-placement/ir3-v2-two-part-copies-by-object-slot2.3mf` still slices, and
`--strict` / `--no-check` preserve the same report and channels.
