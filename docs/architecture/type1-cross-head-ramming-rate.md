# Type1 cross-head ramming rate

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`)
loads the outgoing filament's `filament_ramming_volumetric_speed` in
`src/libslic3r/GCode/WipeTower.cpp:2126–2139`. A nil value or a value within
`EPSILON` of −1 resolves to `filament_max_volumetric_speed`. Dividing by
the tower's filament area gives the extrusion rate in mm/s. The `_nc`
option supplies the separate same-head rate.

`WipeTower.cpp:3695–3700` selects the cross-head rate for an extruder change
and the `_nc` rate for a nozzle change on the same head. The initial feed
is 60 times the extrusion rate divided by the ramming flow. Solid rows cap
that feed at 2400 mm/min, and thick bridges use the lower of that feed and
the rate converted with the 0.2 mm layer flow. At `:3727–3746` the writer
uses the selected ramming limit for both rows and connectors.

Carry that rate through `type1/filament.rs` to `Generator::change_nozzle`
in `type1/nozzle_change.rs`. Replace the current cross-head use of the
ordinary wipe limit with the outgoing filament's resolved ramming limit.
Use the shared feed calculation for both head paths. Row reservation,
row counting, tower return positioning, and thermal scheduling are owned
by their existing paths.

`WipeTower2.cpp:1207–1220`, `:1547–1558`, and `:2284–2286` describe the
Type2 multi-tool path. It sets its rate from `filament_multitool_ramming_flow`
and derives duration from volume divided by flow. That path and its
planned reservation are outside this Type1 slice.

## Public behavior

Compare the complete ordered Native, API, and CLI G-code with only the
generator banner normalized. Use an H2C 0.6 mm and an H2D 0.4 mm project
with two filament slots on different heads and defined toolchange XY.
On each printer, change only the outgoing slot's
`filament_ramming_volumetric_speed` from −1 to 2 mm³/s. The first H2C
ramming row changes from `F5283` to `F352`, and the H2D row changes from
`F7836` to `F627`. The paired controls exercise the fallback rate.
