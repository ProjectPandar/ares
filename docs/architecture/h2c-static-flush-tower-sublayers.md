# Group resolved sublayers with the H2C prime tower enabled

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`)
resolves mixes before static Auto For Flush grouping
(`GCode/ToolOrdering.cpp:443–450,2674–2737,2903–2923`). The tower plans
changes from the resolved layer tools and their nozzle assignments
(`Print.cpp:5341–5431`). Its tool change runs before the corresponding
object paths (`GCode.cpp:7510–7539`); mixed-slot paths still use their own
component sub-Z and flow (`:7817–7847`). The tower does not make a
resolved sublayer an unresolved logical tool.

In `gcode_emit/tool_ordering/filament_group/context.rs`, remove the
extra refusal for a tower-enabled layer with resolved sublayers. Use the
existing physical tool lists, logical-slot restriction expansion, and
static map merge. Retain the unresolved logical-tool error and the
existing scope for other grouping modes and by-object printing. Use the
existing `gcode_emit/wipe_tower/type1` and layer-emission modules for tower
planning and G-code. Where the defined input reveals a difference, port
the corresponding upstream planning or emission behavior rather than
introducing a new grouping refusal.

## Witnesses

The H2C 0.6 GUI can save a project with the prime tower, Skip points, and
active gradient sublayers all enabled. In Printer Settings → Machine
G-code → Change filament G-code, end the template with an unconditional
`G1` using `wipe_tower_wait_pos_x` and `wipe_tower_wait_pos_y`.
`WipeTowerIntegration::append_tcr` supplies those positions before template
expansion and return-path generation (`GCode.cpp:1349–1363,1470–1475,1513–1538`).
The stock-template GUI save with an unset return coordinate remains an
[undefined-behavior witness](2026-10-30-tower-return-travel-uninitialized-read.md)
only; do not use it as a parity fixture or reproduce that read.

Run live Native `--slice 0` before Ares in both lanes on the exact GUI
save and the controls. Use synthetic parity inputs for the defined tower
path with sublayers on and off, alongside the tower-off mixed-slot cases.
The active gradient uses varying split heights and only physical-filament
usage. Verify both return coordinates in the tower toolchange, the resolved
maps, and complete ordered Native/API/CLI output with only the established
timestamp normalization. Require raw API/CLI equality; do not commit
Native G-code.
