# Incoming-tool priming on sequential H2C prints

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`)
selects the incoming object's filament before the lift and origin move in
`src/libslic3r/GCode.cpp:4639–4716`. A logical filament change invokes
`GCode::set_extruder` with the incoming object's first-layer height and
by-object flag. `GCode.cpp:10990–11474` supplies the toolchange lifecycle.

`crates/ares-core/src/project_slice/gcode_emit/layers/transition.rs`
ports this order and calls `tool_transition` for the incoming tool.
The H2C witness covers a towerless by-object print with two spaced
cubes and explicit manual assignments to different heads. Verify that
the incoming tool and filament start G-code precede the origin move.
With both cubes assigned to the same filament, the control travels
to the origin without selecting the second tool. Compare the complete
Native, Core API and CLI outputs in both reference modes. The by-layer
H2C control also runs alongside these cases.

Dynamic grouping, wipe-tower priming, and KMedoids are deferred.
