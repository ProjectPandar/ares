# Type1 cross-head ramming precooling cap

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`)
computes the outgoing filament's cooling duration in `WipeTower::set_extruder`
(`src/libslic3r/GCode/WipeTower.cpp:2142–2176`). Lines 2144–2152 initialize
zero durations per physical extruder and read the normal and initial-layer
nozzle temperatures, using −1 for nil. Lines 2153–2165 activate cross-head
precooling when `enable_pre_heating` is enabled and
`filament_pre_cooling_temperature` is neither nil nor zero. For each physical
extruder with a defined `hotend_cooling_rate`, divide
`max(0, nozzle temperature − precooling target)` by that rate. Compute the
normal and initial-layer durations separately.

`WipeTower::ramming` derives ordinary and thick-bridge feeds from the resolved
volumetric ramming limit at `WipeTower.cpp:3695–3700`. Lines 3702–3710 use the
horizontal span of the cleaning box and the row count after the solid-row
adjustment. Lines 3711–3717 select the outgoing filament's durations for the
physical extruder mapped on that layer. An unmapped filament has zero duration.
At lines 3718–3726, cross-head changes use the initial-layer duration on the
first tower layer if it exceeds `EPSILON`. Otherwise they use the normal
duration if it exceeds `EPSILON`. A selected duration caps both feeds at
`60 × row count × row span / duration` in mm/min. Lines 3727–3746 use the
capped feeds for rows, thick bridges, and row connectors.

Port the cross-head duration inputs through
`crates/ares-core/src/project_slice/gcode_emit/wipe_tower/type1/filament.rs`.
Apply the cap in `type1/nozzle_change.rs::Generator::change_nozzle` using the
resolved outgoing head and the final planned row count before row emission.
The adjacent same-head `_nc` temperature command (`WipeTower.cpp:3680–3690`),
tower reservation and return travel, Type2 ramming, and the processor's
thermal-command scheduling are outside this slice.

## Public behavior

Compare complete ordered Orca, Ares API, and Ares CLI G-code with generator
banner normalization. Use stock-derived H2C 0.6 mm and H2D 0.4 mm projects
with two filament slots on distinct heads and tower skip points disabled.
Keep both volumetric ramming limits at fallback and thermal preheating
enabled. Change only the outgoing slot's cross-head precooling target from
0 to 200 or 180 °C. The first H2C ramming row uses `F5283`, `F161`, and `F81`,
respectively. The first H2D row uses `F7836`, `F324`, and `F162`. The X/Y/E
values of each corresponding row agree across the three settings.
