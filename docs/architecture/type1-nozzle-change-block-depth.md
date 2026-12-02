# Advance Type1 ramming blocks by their reserved depth

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`)
selects Type1 for BBL printers regardless of the configured tower type
(`src/libslic3r/Print.hpp:1347`). In `src/libslic3r/GCode/WipeTower.cpp`,
`WipeTower::ramming` gives its cleaning box the planned `nozzle_change_depth`
(`3673–3677`). Solid spacing, row count, and the cleaning-box bound determine
the extrusion actually emitted (`3695–3747`). For a positive planned row
count, the block cursor advances by the reserved depth (`3753–3755`), even
when the rows occupy less than the reservation. The next filament's wipe
entry uses that cursor (`3533–3556`).

The destination is `Generator::change_nozzle` in
`crates/ares-core/src/project_slice/gcode_emit/wipe_tower/type1/nozzle_change.rs`.
Replace the emitted-row-count × pitch calculation, which is an incomplete
stand-in for the source cursor update. Reuse the depth on the planned
change and the source's positive-row-count condition. Do not change how
ramming rows or reverse travel are emitted, how the reservation is planned,
ToolOrdering, volume or head maps, templates, or the time estimator.

Compare the stock H2C 0.6 mm machine, Standard process and two Bambu PLA
Basic slots on two synthetic cubes, manually assigned to opposite heads.
Disable `prime_tower_skip_points` so `GCode.cpp:1514–1520` returns
without parsing the stock change script's unset X coordinate. Leave the
script intact. Use the same settings with the prime tower disabled as a
control.
Both runs must use both filaments and issue `T0` and `T1`. Compare Native,
public API and CLI through the strict ordered G-code comparison with the
existing generator normalization, in the official and seeded reference
modes. The first wipe entry after the initial head change distinguishes the
reserved depth from the emitted row span. Retain the adjacent Type1 tower
and H2C cases. Other nozzle sizes and the TPU tower layout are outside this
port; diagnose any remaining differences without changing their behavior.
