# Type1 same-extruder ramming

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`)
compares physical nozzle groups to decide whether to ram
(`src/libslic3r/GCode/WipeTower.cpp:5547–5558`). `tool_change_new`
(`:3499–3507`) uses the old and new filaments and their current groups.
Different groups on the same extruder select the nozzle-change member of
each ramming pair. Different extruders select the extruder-change member.
The change length and rate feed tower planning (`:2023,2136–2139,3115,3180`).
The old filament's reverse time selects the same member when testing the
length and duration (`:2180–2182,3339–3344`), when traversing the ramming
box (`:3763–3789`), and when sizing category spacing (`:4703–4710`).

Follow the static same-extruder `M632` and `M633` sequence in `ramming`
(`:3623–3633,3680–3690,3756–3799`). The first pair notifies firmware
before ramming and encloses any configured precool. The second pair
surrounds post-ramming travel. Select the same-extruder flow limit and
configured precool values from their nozzle-change members
(`:2157–2174,3695–3727`). Use the nozzle-change wipe volume when the groups
share an extruder (`:3137–3158`).

Carry the resolved groups through `ares-core` tool ordering into Type1
planning, tool changes and emission under `project_slice/gcode_emit/`.
Use the same static grouping and tower behavior for the Orca-compatible
CLI, the convenience subcommand and the slicing API. For the rack-equipped
`Manual` mode, keep the user-selected extruders and derive the groups at
`GCode/ToolOrdering.cpp:1824–1827` and its multi-nozzle grouping boundary.
Dynamic rack assignments and idle-hotend scheduling are separate upstream
boundaries.

Compare complete ordered G-code for the explicit selected-plate and embedded
all-plates actions against each Native lane. Exercise the stock nonzero
nozzle-change travel and a zero-travel control. Compare saved `Nozzle Manual`
and `Manual` projects through the convenience subcommand and public API.
