# Select the skirt start angle at emission

OrcaSlicer 2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) resolves `skirt_start_angle` when it emits a skirt. Use the resolved object configuration for that call, including inherited defaults and object overrides.

| Skirt path | Object that supplies the angle |
| --- | --- |
| Combined | Use the object of the representative layer. `GCode::process_layer` selects the first object layer in the chunk, with the first support layer as fallback. The combined call passes `layer.object()->config().skirt_start_angle`. See `GCode.cpp:6605–6632` and `GCode.cpp:7468–7475`. |
| Per-object, by layer | Use the object of the instance visit that emits the group. `generate_object_skirt_group` looks up the group by object and instance IDs and calls `generate_skirt` with the visiting object's angle. If several instances share a group, the visit that actually emits its first skirt supplies the angle. See `GCode.cpp:5997–6016` and `GCode.cpp:7603–7607`. |
| Sequential (by object) | The chunk is scoped to the active instance. A combined skirt uses the representative layer of that chunk when it emits. A per-object skirt uses the active instance's object via the same group call as by-layer printing. Apply the existing schedule and shared-group admission rules. See `GCode.cpp:6580–6603` and `Print.cpp:4416–4418`. |

`generate_skirt` calls `Skirt::find_start_point` with the supplied angle on the first loop of the first layer (`GCode.cpp:5930–5969`). Subsequent loops use the existing cursor-based seam placement. `Print::_make_skirt` owns group membership and loop geometry (`Print.cpp:4173–4257`).

Ares currently captures the first resolved object's angle in `SkirtPlan` (`project_slice/gcode_emit/skirt/generate.rs:58,205`). Use the representative object already selected before visit sorting in `layers/drive.inc` for combined emission. Use the existing object index in `layers/object_skirt.rs` for per-object group emission. Sequential phases already use these emission paths (`layers.rs:196–249`). This change concerns angle selection alone.

## Regression cases

Use the stock Ender-3 project `tests/parity/per-object-skirt/disjoint.3mf`, which prints two separate prism skirts. The default-angle project is the control. In one target, set only the non-first source object, ID 3, to `45°`. Native starts that object's first skirt at `X149.779 Y119.431` instead of `X130.221 Y100.569`. In the other target, set only ID 2 to `45°`. Its own skirt uses the override, while the preceding visit to ID 3 uses the default. Both targets retain the same geometry, object placement, and plate options.

Compare complete ordered Native, validated API, and CLI G-code in the Official and Seeded lanes using the existing generator-line normalization.
