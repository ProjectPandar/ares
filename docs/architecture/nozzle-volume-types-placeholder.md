# Nozzle-volume types in G-code templates

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) builds `nozzle_volume_types` as a string vector indexed by logical nozzle group ID. `GCode.cpp:296–319` returns an empty vector when the nozzle grouping result is absent. With a grouping result, it finds the highest group ID among the nozzles assigned to the result's used filaments. It uses zero as the maximum when no assignment resolves. It allocates through that maximum, fills each entry with `Standard`, then replaces entries that have a group with its serialized volume-type name. A filament can contribute multiple group IDs when the grouping result tracks assignments by layer (`MultiNozzleUtils.cpp:371–416`).

Publish the vector alongside `nozzle_diameter_at_nozzle_id` through the existing diameter publication in `project_slice/gcode_emit/machine/first_filaments.rs` and its writer-refresh callers. Derive its length from the used-filament assignments in the resolved nozzle grouping and its values from the logical group inventory. Preserve the current diameter vector, whose length follows the consecutive group inventory (`GCode.cpp:279–291`).

| Upstream context | `GCode.cpp` publication |
| --- | --- |
| Wipe-tower outgoing filament end | `:1193` |
| Wipe-tower filament change | `:1304` |
| Wipe-tower incoming filament start | `:1601` |
| Machine-start parser initialization | `:3772` |
| Initial Bambu filament-start script | `:4427` |
| Shared filament-end and machine-end override | `:4858` |
| Ordinary `set_extruder` filament change | `:11239` |

Compare public slicing API and CLI output with official and seeded Native. Use separate machine-start and machine-end tests for each stock project. The H2C left-only print emits `Standard` alone. The H2C High Flow right-only print emits `Standard` followed by `High Flow`. Ender-3 exposes a one-element vector. Use the H2C Standard and High Flow dual-head print to observe both volume strings in `change_filament_gcode`. Each test appends one marker to the selected template and checks the rendered result. Retain four separate diameter controls covering machine start and end for the H2C right-only print and Ender-3.
