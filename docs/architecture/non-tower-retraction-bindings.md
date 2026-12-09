# Non-tower change-filament retraction values

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) provides two different retraction values to `change_filament_gcode` in the non-tower `GCode::set_extruder` path. Both are scalars in millimeters; neither is selected by the template's implicit incoming filament index.

| OrcaSlicer source | Ares behavior |
| --- | --- |
| `GCode.cpp:11155–11174,11240–11242`, `Config.hpp:676–680` | Publish `filament_retract_length_nc` from the resolved outgoing filament's nozzle-change retraction setting, rounded through `float`. Use zero when there is no outgoing filament. The scalar shadows the project vector of the same name in this template only. |
| `GCode.cpp:11058–11065,11243–11245,11344–11355`, `GCodeWriter.cpp:833–849` | Publish `new_extruder_retracted_length` from the incoming filament's live or parked axis after the outgoing retract, before the template renders and before the incoming tool is selected. The shared extruder registry already supplies the share-aware read and returns zero for an unknown incoming filament. |

Place both bindings in `project_slice::gcode_emit::tool_transition::change::dynamic`, the Ares counterpart of the per-call configuration in `GCode::set_extruder`. Read the existing resolved filament settings and extruder registry without introducing writer state. Keep the Type1 template path, single-filament early return (`GCode.cpp:10999–11055`), project option serialization, and other custom templates unchanged.

The H2D 0.4 mm stock change template consumes the incoming value in `M620.10 R…` with the tower disabled. An isolated return project keeps that stock command and changes back to a parked extruder, distinguishing its nonzero retraction from the initially unused axis. The no-read and single-filament controls keep their output unchanged; the tower-on control exercises the existing Type1 binding.

The H2C stock change template consumes the outgoing value in `M620.11 O1 T[filament_retract_length_nc]`. Its non-tower witness isolates that unchanged command and uses distinct per-filament lengths so a tool change from filament 0 to 1 reads 8 mm, and the reverse reads 13 mm. The rest of the H2C template, including `wipe_tower_center_pos_valid`, is outside this slice. The paired tests exercise live Native, the public Ares API, and the CLI.
