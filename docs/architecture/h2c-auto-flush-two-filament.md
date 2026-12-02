# H2C static Auto For Flush with two used filaments

## OrcaSlicer boundary

Source pin is OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).
`src/libslic3r/GCode/ToolOrdering.cpp:1807–1854` dispatches multi-nozzle
Auto For Flush to `FilamentGroup`, then selects between the result and the
master-preferred assignment (`1682–1745`). With an empty inventory the
first candidate wins.

`src/libslic3r/FilamentGroup.cpp:1090–1105,1314–1329` dispatches flush mode
and selects its result. `955–976` selects the small enumeration, which
visits physical nozzle assignments in mask order, deduplicates equivalent
nozzle assignments, and ranks by placement and capacity preference followed
by flush score and the master penalty (`272–416`). Equal-ranked assignments
keep the first candidate. The static context unconditionally sets `BestCost`
(`ToolOrdering.cpp:1623`), so the `BestFit` capacity bonus does not apply.
The context copies `filament_is_support` into `is_support` but never sets
`usage_type` (`ToolOrdering.cpp:1593–1602`), which defaults to `ModelOnly`
(`FilamentGroupUtils.hpp:34–42`). Even a filament used only for support does
not receive the `SupportOnly` preference in this call path.

## Rust scope

Extend the existing `crates/ares-core/src/project_slice/gcode_emit/tool_ordering/filament_group`
context and enumeration to cover static two-head Auto For Flush with two
used filaments and an empty hardware inventory. Use the existing nozzle
context, sequence scoring, and map publication to carry the selected physical
nozzle IDs into G-code. Apply the upstream master preference when the swap is
legal. The existing bounded solver is the port boundary for the upstream small
enumeration.

Loaded AMS inventory, detailed nozzle inventory, wider multi-nozzle
enumeration, dynamic mapping, selector operation, and Auto For Match are
deferred. Prime tower behavior is outside this slice.

## Verification

Compare complete G-code from Ares and Native for stock H2C 0.6 presets, two
synthetic PLA cubes, and prime tower disabled. Run the existing H2C
single-filament Auto For Flush control and neighbouring filament grouping
cases with both reference configurations.
