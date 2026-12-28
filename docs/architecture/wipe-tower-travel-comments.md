# Wipe-Tower Travel Comment Parity (`GCode.cpp:1068, 1156, 1240, 1516, 1543, 1547, 1744, 1808`)

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/GCode.cpp`:
  - `1068`, `1156`, `1744`, `1808`: Type-0/Type-2 wipe-tower approach and finish-layer travel calls pass `"Travel to a Wipe Tower"` to `gcodegen.travel_to(..., erMixed, ...)`.
  - `1240`: Type-1 (`WipeTower` new) multi-nozzle change start travel passes `"Move to nozzle change start pos"` to `gcodegen.travel_to(..., erMixed, "Move to nozzle change start pos", ...)`.
  - `1516`, `1543`, `1547`: Type-1 post-toolchange start travel (both direct and `wipe_avoid_perimeter` routed segments) passes `"Move to start pos"` to `gcodegen.travel_to(..., erMixed, "Move to start pos")`.

## Ares Destination Boundary

- `crates/ares-core/src/project_slice/gcode_emit/motion/path/start_travel.rs`:
  - Replace the hardcoded `" ; Travel to a Wipe Tower"` literal in `tower_travel` with a typed `TowerTravelComment` enum (`WipeTower`, `StartPos`, `NozzleChangeStartPos`) formatted only when `state.options.gcode_comments` is enabled.
- `crates/ares-core/src/project_slice/gcode_emit/motion/tower.rs`:
  - Pass `TowerTravelComment::WipeTower` from `travel_to` and `entry_travel`, `TowerTravelComment::NozzleChangeStartPos` from `type1_travel` (`GCode.cpp:1240`), and `TowerTravelComment::StartPos` from `type1_travel_scaled` (`GCode.cpp:1516, 1543, 1547`).

## Included Upstream Behavior

- Exact `gcode_comments=1` travel comment parity across Type-0/Type-2 wipe-tower travels (`Travel to a Wipe Tower`), Type-1 post-toolchange travels (`Move to start pos`, with and without perimeter avoidance), and Type-1 multi-nozzle change start travels (`Move to nozzle change start pos`).
- Output with `gcode_comments=0` stays byte-identical.

## Deferred Upstream Behavior

- Other `gcode_comments=1` extrusion annotations (such as Small-Area Infill Flow Compensation comments at `GCode.cpp:10078-10290`) are handled in separate source-cited slices.
