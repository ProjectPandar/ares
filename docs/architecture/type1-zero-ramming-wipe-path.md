# Type1 zero-row ramming wipe path

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`)
computes the initial nozzle-change row count in `WipeTower::ramming`
(`src/libslic3r/GCode/WipeTower.cpp:3635–3645`). It divides the planned
ramming length by the cleaning box width and rounds up. The start marker
and same-head `M632` / optional precooling / `M633` preamble at lines
3680–3690 run regardless of the count. The branch starting at line 3695
requires a positive initial count. It contains row emission and the
post-ramming results: re-arm, reverse travel or wipe-path construction, and
close at lines 3756–3800. The end marker at line 3802 is unconditional.

`src/libslic3r/GCode.cpp:1251–1256` clears the pending wipe path, copies the
nozzle-change result's path, and retracts. With zero rows there are no path
points to copy, so no XY wipe accompanies the retraction.

Port that initial-count guard in `Generator::change_nozzle` in
`crates/ares-core/src/project_slice/gcode_emit/wipe_tower/type1/nozzle_change.rs`.
The current empty reverse-travel result falls through to a two-point wipe
path even when the initial count is zero. Leave the path empty when the
branch is not entered. Preserve the nozzle-change markers, same-head
precooling, positive-count reverse travel and wipe behavior, and the
existing consumer in `type1/emit.rs`. Do not change the adjusted solid-row
count, feed limits, retraction math, or the ordinary tower-departure wipe.

## Public behavior

Compare complete ordered Orca, Ares API, and Ares CLI G-code with only the
generator banner normalized. On the H2C 0.8 mm rack project, compare
`filament_change_length_nc` at 0, 0.5, and 4 mm. At zero, the first
nozzle-change block carries the same-head preamble, but no ramming
extrusion. The following retraction is `G1 E-2` without an XY wipe. The
same outcome holds with `filament_pre_cooling_temperature_nc` set to zero,
which removes the precooling commands without removing the preamble.

On the cross-head H2C 0.6 mm and H2D 0.4 mm projects, compare the stock
ramming lengths with `filament_change_length` set to zero. The zero-row
blocks retain their boundary markers and omit the XY wipe on retraction.
The projects have two slots and tower skip points disabled; the H2D uses
explicit toolchange XY.
