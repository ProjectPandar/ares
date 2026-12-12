# Object extruder above the filament count after an undo

`x1c-cube-extruder-3-of-2.3mf` is an OrcaSlicer 2.5.0 GUI save. The GUI opened the X1C cube project with three
Bambu PLA Basic slots in `#0086D6`, `#F4EE2A` and `#96A53B`. It assigned the cube to 3, then to 2, deleted
slot 3 and undid. The undo restores the object's `extruder` 3 (`UndoRedo.cpp:1009-1022`); the Delete left two
filaments. The save writes the object's `extruder` 3 with two `filament_settings_id` entries.

Input SHA256:
`546dbb7305fe09f86d5781e8f70e6353564b9409d99dee5ef1ad361fabe33bb0`.

The web test does the same steps in the browser and asserts that the browser's save carries the same object
`extruder` as this file, and nothing more. Its oracle, `tools/chain-probe/extruder-clip`, slices the browser's
save. This file cannot be that input: its label ids are the GUI session's runtime ids
(`Model.hpp:1433-1441`), and it carries `extruder_ams_count`, `extruder_nozzle_stats` and an `identify_id` that
the GUI composes on save. Native outputs are not committed.
