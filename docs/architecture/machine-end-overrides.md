# Machine-end filament, extruder, and nozzle overrides

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) shares one override config across filament-end and machine-end rendering (`GCode.cpp:4850–4878`). Each filament-end slot sets four values together.

| Placeholder | Value |
| --- | --- |
| `current_filament_id` | Zero-based logical filament slot |
| `filament_extruder_id` | The same logical filament slot |
| `current_extruder_id` | Zero-based physical extruder from the applied `filament_map` |
| `current_nozzle_id` | Logical nozzle group at the current layer, or the physical extruder when grouping is absent |

`GCode.cpp:5059–5064` delegates physical selection to `Print.cpp:5014–5020`, which subtracts one from the mapped extruder and returns zero for a missing slot. The nozzle helper in `GCode.cpp:241–247` uses `MultiNozzleUtils.cpp:454–464`. An unresolved filament in a present grouping result yields `-1`.

In SEMM, the override uses the writer's active logical filament. In non-SEMM, it uses each configured filament-end slot in order, and machine end inherits the final slot even when its script is empty. The parser uses the override ahead of its persistent config (`PlaceholderParser.cpp:993–1001`). The machine-end parser's separate filament argument remains the active writer filament. If there is no loop entry, parser lookup uses the underlying config.

In `project_slice/gcode_emit/finish.rs`, derive all four values from one slot and apply the override after refreshing writer state. Select each slot before testing whether its script is empty. For machine end, carry forward the final slot selection and keep the writer's active filament as the parser argument. Use the resolved filament map and the existing nozzle selector for the corresponding supported routes.

Observe the custom end markers through the public slicing API and CLI against official and seeded Native. The stock H2C SEMM and iQ TiQ2 non-SEMM witnesses both finish printing on `T0` after `T1`. TiQ2 has two end slots and an empty final script. The Native logical slot is `0` on H2C and `1` on TiQ2. In these fixtures the physical and nozzle IDs coincide with their respective selected slots. Probe `current_extruder_id` for the missing binding and `filament_extruder_id` independently for the wrong TiQ2 value. The existing nozzle binding matches both routes and serves as a control alongside the `current_filament_id` coverage.
