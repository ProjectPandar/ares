# Object operations table (TODO 851)

Source: `GizmoObjectManipulation.cpp:755-1100` (`do_render_move_window`, `do_render_rotate_window`, `do_render_scale_input_window`). Picture: `~/ares-evidence/w39/fields-pic/orig-move-tool.png` (original Move), `~/ares-evidence/w39/todo851/orig-rotate.png`, `orig-scale.png`; Ares today `~/ares-evidence/w39/fields-pic/ares-tools-1280.png`.

## Original table

One header row `X / Y / Z` (axis colours: X red, Y green, Z blue, `GizmoObjectManipulation.cpp:869-900`), then one row per quantity with three fields and the unit at the end; the Move window also has the coordinate combo (World/Object), the Align rows and Drop, the Rotate window Reset-relative/Reset-absolute buttons, the Scale window Scale/Size rows, reset-scale button and "Uniform scale" checkbox (`:880-1110`, `:1140-1280`, `:1350-1500`).

| Group | Row label | Fields | Unit | Reset / extra |
|---|---|---|---|---|
| Move | Position (World) / Relative (Object) | X, Y, Z | mm/in | Drop, Align/Distribute rows |
| Move (group) | Translate | X, Y, Z | mm/in | relative zeros |
| Rotate | Rotate (relative) | X, Y, Z | ° | Reset current rotation button |
| Rotate | Rotate (absolute) | X, Y, Z | ° | Reset to real zeros button |
| Scale | Scale | X, Y, Z | % | Reset scale button, Uniform scale |
| Scale | Size | X, Y, Z | mm/in | Uniform scale |
| Move | Reset rotation / Drop | (buttons) | – | Reset current rotation, Drop, Done (Move window) |

## Ares today

`sidebar/ObjectManipulation.tsx` and `sidebar/GroupManipulation.tsx` render each group as `Fields` (a label line followed by three fields on separate lines: `ManipulationFields.tsx`), so with an imported object selected the "Object operations" panel stands between Objects and Process and is five blocks tall (Position, Rotate relative, Rotate absolute, Scale, Size); on an iPad 1080 px screen Process starts around 1996 px. Field names for tests are `Position X` … and must stay. Touch screens keep 44 px field height and 16 px text; the original's table puts one header `X / Y / Z` row and one row per quantity with three fields side by side and unit at the end.


## Page implementation (2027-01-02)

`ManipulationFields.tsx::ManipulationTable` renders the X/Y/Z header and one row per quantity; `ObjectManipulation.tsx` builds rows from the same core calls (`setInstancePosition`, `setInstanceRotation`, `setInstanceScale`, `setInstanceSize`, `resetInstanceScale`) and keeps `CoordinateField` for the draft rule. The phone rule below 640 px makes the table a bottom sheet (bottom 10px, max-height 44%, overflow-y auto); coarse pointers use 44 px fields. Known red from batch 10e, not this table: a clicked part of an object with two copies selects parts of both copies (`groupOperations`, `groupTransform` two-parts cases); W45 repair 9d67354c46 arrives as row 16.
