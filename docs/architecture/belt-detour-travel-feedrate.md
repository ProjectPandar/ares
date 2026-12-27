# Belt detour travel feedrate per leg

Reference: OrcaSlicer v2.5.0, `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.
Upstream paths below are relative to `src/libslic3r/` unless noted.

## Upstream boundary

- `GCode.cpp:10635-10691` emits every routed travel leg through its own
  writer call. A two-point travel calls `travel_to_xyz` with the endpoint and
  `z == DBL_MAX ? m_nominal_z : z`. A detour calls `travel_to_xyz` on the
  first leg with `m_nominal_z`, `travel_to_xyz` with `z` on the last leg, and
  `travel_to_xy` on every intermediate leg. When exclusion volumes reroute the
  travel, every leg goes through `travel_to_xyz` with the interpolated Z of
  that leg. The historical spiral-vase branch calls `travel_to_xy` on every
  leg.
- `GCodeWriter.cpp:885-893` computes `travel_to_xy`'s speed at the leg's
  destination XY and the writer's live `m_pos.z()`. `GCodeWriter.cpp:993-999`
  computes `travel_to_xyz`'s speed once from the call's destination x, y, and
  original `point.z()` before any lift raises `dest_point`; on a belt the
  pointwise speed is used for the move and its lift, and the `uses_pointwise`
  false path keeps the raw configured travel speed for non-belt moves. The
  slope lift inside the pending-lift branch uses the same per-call
  `travel_speed`; `_travel_to_z` computes its own speed at the live XY and
  raised Z.
- `GCode.cpp:3476-3498` installs the pointwise first-layer test only for
  `belt_printer.value`; non-belt writers keep their existing speed selection.

## Ares destination boundary

- `crates/ares-core/src/project_slice/gcode_emit/motion/path/start_travel.rs`
- `crates/ares-core/src/project_slice/gcode_emit/motion/path/start_travel/approach.rs`
- `crates/ares-core/src/project_slice/gcode_emit/motion/path/start_travel/approach/move_emit.rs`
- `crates/ares-core/src/project_slice/gcode_emit/motion/path/start_travel/approach/waypoints.rs`
- `crates/ares-core/src/project_slice/gcode_emit/motion/travel/lift.rs`

## Included behaviour

- The first-travel approach selects the feedrate for the actual first leg
  target (`travel_x`, `travel_y`, `leg_z`) rather than the final path target.
- Pure `travel_to_xy` legs (lifted pure-XY branches, same-Z no-move legs, and
  the spiral-vase path) select at their own destination XY and live writer Z.
- The slope lift emitted while consuming a pending lift uses the first leg's
  target speed; normal and spiral lift Z moves keep `_travel_to_z`'s live-XY
  and raised-Z speed.
- Each detour waypoint keeps its own target speed and updates the writer's
  tracked current feedrate; a single-leg travel leaves the leg's speed as the
  tracked current feedrate. `state.travel_feedrate` is restored after the
  first-travel approach.
- Origin travel already selects per leg through `origin_feedrate`; non-belt
  output stays byte-identical.

## Deferred

- No changes to route geometry, retraction choices, lift modes, wipe motion,
  or non-belt pointwise behavior.

## Failure modes

- Computing one pointwise speed at the final path target and reusing it for
  the first leg gives the first detour move the final leg's speed.
- Using the leg's target Z for a lifted pure-XY `travel_to_xy` leg ignores the
  live raised writer Z.
- Leaving the temporary force onto `state.travel_feedrate` after the approach
  leaks the first-leg speed into subsequent emissions.
- Updating detour waypoints without refreshing the tracked current feedrate
  makes the next move's F-word deduplication use the first leg's speed.
