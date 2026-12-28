# SpiralVase tower entry lift and layer-change Z

`WipeTowerIntegration::append_tcr2` (`OrcaSlicer/src/libslic3r/GCode.cpp:1700-1756`)
first calls `writer.unlift()`, captures the writer Z, then, when travelling to
the tower, calls `GCode::retract(false, false, lift_type)` before
`travel_to` and `GCode::unretract()`. With spiral vase enabled,
`GCode::retract` reaches `GCodeWriter::lazy_lift(..., /*spiral_vase=*/true)`
(`GCodeWriter.cpp:917-924`), which emits the Z lift immediately after the
retraction (`G1 E-.8`, `G1 Z.6`) and records `m_lifted`. The travel therefore
emits its acceleration after that lift and arrives with XY only, and
`GCode::unretract()` (`GCode.hpp:311`, `GCodeWriter::unlift` at
`GCodeWriter.cpp:1541-1550`) restores Z before unretracting
(`G1 Z.2`, `G1 E.8`). A deferred `m_to_lift` instead puts acceleration before
the lift, lets the travel consume the lift, and leaves an extra lift/restore.

Separately `GCode::change_layer` (`GCode.cpp:8464-8480`) emits the spiral Z
move through `GCodeWriter::travel_to_z` (`GCodeWriter.cpp:1156-1173`), which
does nothing when `will_move_z` is false and only adjusts `m_lifted`. Ares must
apply the same `will_move_z` gate in `SpiralVaseFilter::append_layer_z`; a
preceding smooth-timelapse Z move otherwise produces a second `G1 Z.2`.

The fix belongs in Ares `gcode_emit::motion::tower::approach_retract` (emit the
immediate spiral-vase lift instead of scheduling a deferred lift) and in
`gcode_emit::spiral_vase::SpiralVaseFilter::append_layer_z` (honor
`will_move_z` and update the tracked lift without a move). It changes only
spiral-vase tower entries and spiral layer-change Z output.
