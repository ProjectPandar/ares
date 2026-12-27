# Assembly-list slicing runs the CLI conflict check

`OrcaSlicer.cpp:7134-7140` rejects a plate whose
`Print::process()` conflict check found intersecting extrusion paths with
`CLI_GCODE_PATH_CONFLICTS` (exit -101). The core conflict checker already
existed, but the assembly-list slice path built a `SlicerContext` without
`.with_cli_path_conflict_check()` and without the CLI `--no-check` value, so
`PathConflictMode::TowerOnly` returned before checking object pairs.

`assembly/slice.rs` and `assembly/export_3mf.rs` now request the CLI conflict
check and forward `--no-check`; the assembly slice error path maps
`GcodePathConflict` through `plate::plate_failure`, producing the same
result.json fields and empty-stderr `-101` exit as direct slicing.
