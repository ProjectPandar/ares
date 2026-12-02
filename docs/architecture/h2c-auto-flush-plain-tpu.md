# Plain TPU in static multi-nozzle Auto For Flush

## OrcaSlicer boundary

Source: OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).
`src/libslic3r/GCode/ToolOrdering.cpp:1824–1841` uses the dedicated TPU
split only when there is one nozzle per extruder. With multiple nozzles,
Auto For Flush sends plain TPU through the same physical-nozzle grouping
as the other filaments. `src/libslic3r/Print.cpp:4913–4981` supplies
physical-extruder and nozzle-volume restrictions. The TPU-specific
cost function in `FilamentGroup.cpp:1331–1375` is not called by this
path (`1090–1105`).

## Rust scope

In `crates/ares-core/src/project_slice/gcode_emit/tool_ordering`, admit
plain TPU in `filament_group::check_scope` for the existing static,
empty-inventory, multi-nozzle Auto For Flush solver. Call
`apply_used_tpu_map` only for single-nozzle-per-extruder printers, preserving
that path's behavior. The multi-nozzle context and its bounded enumeration
continue to own placement and map publication; the material type does not
bypass their physical and volume restrictions.

Manual and match modes, reported inventories, hybrid nozzles, dynamic
mapping, k-medoids, sequential whole-plate grouping and sequential
incoming-tool priming are outside this slice.

## Verification

Use stock H2C 0.6, one Bambu TPU 95A HF slot and two PLA Basic slots,
three synthetic cubes and no prime tower. Use the Native-selected map
and compare the full G-code from Native, the public Core API and Ares
CLI with both reference configurations. This input places one PLA on
the same head as TPU, so the dedicated TPU split cannot match it.
