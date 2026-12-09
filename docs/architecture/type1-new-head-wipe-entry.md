# Enter the Type1 wipe directly on the new head

In OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`),
`src/libslic3r/GCode/WipeTower.cpp:3509–3527,3544–3548` sets
`m_current_tool` to the incoming filament before writing the material
label. `WipeTower::tool_change_new` goes from loading to `toolchange_wipe_new`
(`3561–3596`): `#if 0` at `3563–3595` disables new-head reverse travel even
with the witness's incoming TPU same-head travel time of 20 s and change
length of 4 mm.

The destination is `Generator::tool_change` in
`crates/ares-core/src/project_slice/gcode_emit/wipe_tower/type1/tool_change.rs`.
Write the incoming material on both sides of the label and remove the
active new-head TPU detour. Retain the chosen wiping entry, physical tool
selection, wipe extrusion, and old-head ramming and reverse travel. This
change does not alter block planning, time estimates, or progress export.

Use two synthetic cubes with a stock H2C 0.8 mm Standard setup, PLA on the
left and TPU on the right. Set `prime_tower_skip_points` to `0` so stock
change scripts take the defined direct return path
(`src/libslic3r/GCode.cpp:1226,1514–1520`). Compare the first tool-change
label and the ordered bytes from the last change-script dwell through the
first wiping XY extrusion against Native, in official and seeded modes.
The public API test covers the new-head regions; the old-head foldback
and downstream estimates are outside this comparison.
