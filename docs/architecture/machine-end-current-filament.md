# Machine-end current filament

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) initializes the persistent `current_filament_id` in `GCode.cpp:3763` and updates it on wipe-tower and ordinary filament changes at `:1577`, `:11003` and `:11412`. The value is a zero-based logical filament ID. The H2C 0.4 nozzle machine preset includes the stock end template that uses this ID in its `M620.11` commands. The 0.6 nozzle preset inherits that template.

`GCode.cpp:4860-4878` passes the same override config to both the filament and machine end scripts. With `single_extruder_multi_material`, the override is the writer's active filament. Otherwise each filament end script gets its own slot index and the machine end inherits the last iterated slot, even if a different filament printed last. If the loop has no entry, machine end sees the persistent value. Override lookup takes precedence over the parser config (`PlaceholderParser.cpp:993-1001`).

Port these bindings in `project_slice/gcode_emit/finish.rs` using the existing end config and end-script loop. Seed the alias from the writer's active logical filament, the same source used by `layer_gcode.rs` for its per-layer override. The existing writer selection state already carries the initial selection and subsequent changes. Set the override before rendering each filament end script so machine end inherits the final value, including from an empty script. The existing end renderer is the compatibility shell for `GCode.cpp:4860-4878`.

The layer-change override, physical extruder and nozzle selectors, and publication at other render sites are outside this slice.

Compare end-script output through the slicing API and CLI against official and seeded Native. Use stock H2C end G-code for a single filament and a defined print with a filament change. Exercise the non-SEMM override with an end vector whose last slot differs from the last printed filament. Use a retained H2C end script and a stock Ender-3 end script as controls that do not read the alias. Check the Native output independently for the intended filament selections before comparing the rendered commands.
