# Type1 outgoing nozzle-change retraction

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) exposes `filament_retract_length_nc` as a scalar in the Type1 `change_filament_gcode` template. It is the configured nozzle-change retraction of the **outgoing** filament, not the incoming filament's setting or the current retraction of either axis.

| OrcaSlicer source (`src/libslic3r`) | Ares behavior |
| --- | --- |
| `GCode.cpp:1277,1318` | Use the outgoing filament from the writer before selecting the next tool. Read its resolved filament configuration, not the incoming index used for template evaluation. |
| `GCode.cpp:1377–1379,1470` | Bind the setting in the per-call template config before rendering. The scalar shadows the project vector only for this call. Match the [non-tower binding](non-tower-retraction-bindings.md): zero when there is no outgoing filament, round a configured value through `float`, and preserve an explicitly nil setting as numeric `nan`. |

The destination is `project_slice::gcode_emit::wipe_tower::type1::dynamic::insert`, where Ares assembles the local template variables before `type1::emit` renders `change_filament_gcode`. Reuse the existing resolved settings and outgoing-value lookup rather than tracking a second filament index or reimplementing nozzle-group selection. The shared template config continues to supply the other variables.

Include the scalar binding on both same-head and cross-head Type1 changes. Verify the stock H2C expression `M620.11 O1 T[filament_retract_length_nc]` in otherwise unchanged synthetic templates: an outgoing setting of 8 mm and an incoming setting of 13 mm must render 8 on the forward change and 13 on the reverse. Compare whole output against Native through the public API and CLI, with equal settings, no template read, and the existing non-tower route as controls.

The H2C template's other expressions, including `wipe_tower_center_pos_valid`, are outside this slice. Leave non-tower and Type2 behavior, incoming parked retraction, nozzle-group resolution, and project option serialization unchanged.
