# Type 1 change-g-code travel start position

## Source boundary

OrcaSlicer v2.5.5 (`3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a`), `src/libslic3r/GCode.cpp:1500-1540`:
when `prime_tower_skip_points` routes around the type 1 tower after a
`change_filament_gcode`, the travel starts from the last tracked head
position before that g-code (`point_to_gcode(last_pos()) - plate_origin_2d`)
with the axes the change g-code names overwritten by
`get_last_position_from_gcode`. v2.5.0 left `gcode_last_pos` uninitialised,
so an axis not moved by the change g-code came from the stack.

Commit `ae457191` (v2.5.5 #17930) defines the initial position. The route
still ends at the tower wipe start and avoids the tower box when the planned
change g-code leaves the head above the tower.

## Rust boundary

- `crates/ares-core/src/project_slice/gcode_emit/wipe_tower/type1/emit.rs`:
  capture the last tracked head position before switching to the incoming tool
  and pass it to the route planner.
- `crates/ares-core/src/project_slice/gcode_emit/wipe_tower/type1/travel.rs`:
  `last_position::scan` starts from that position in G-code coordinates
  instead of zeros; unchanged axes keep the head position, named axes come
  from the change G-code.

## Verification

Parity test `type1_change_travel_start`: rewrites `bbl-type1-tower/enabled.3mf`
with the two cubes behind a type 1 tower at `(80,60)`, `change_filament_gcode =
G1 Y190 F18000`, and checks the first travel move after each change line
against official v2.5.5 with skip points on and off.
