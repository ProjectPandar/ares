# Speed of short support extrusions

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`)
selects the speed in `src/libslic3r/GCode.cpp:9011–9033,9074–9084`.
The configured threshold is a radius in mm. `SMALL_PERIMETER_LENGTH`
(`src/libslic3r/libslic3r.h:94`) converts it to a circumference in scaled
units. Orca compares the whole path, multipath, or loop length against that
limit before extrusion. Nested collections apply the rule to their children.
The support roles are defined at `src/libslic3r/ExtrusionEntity.hpp:113–118`.

`src/libslic3r/GCode.cpp:2185,7627–7628,7695–7701,7861–7862,8094–8097`
loads the active object configuration and reads the settings from the active
nozzle column. `support_interface_speed` is the percentage base for interface
extrusions. `support_speed` is the base for support and transition extrusions.
A nonzero literal speed is in mm/s. A configured zero selects half the base
speed. The existing role speed applies when the path is longer than the limit,
the result is nonpositive, or the path is ironing.

The Rust destination is `crates/ares-core/src/project_slice/gcode_emit/motion/`.
The typed region options are already declared in
`crates/ares-core/src/options/process_options/region_source.rs`. The motion
options bind the threshold and float-or-percent for the active nozzle.
`support.rs` passes the selected speed to `path::emit_with_speed`, extending the
existing support emission route. The current first-layer limits, volumetric
limits, and cooling postprocessing remain in the shared path. Support geometry,
chaining, and the ordinary wall speed rule are outside this slice.

The K1 grid support project exercises the rule through the public slice API and
CLI. Disable filament cooling slowdown in the project to expose the role speed.
A zero threshold uses the existing 150 mm/s support and 80 mm/s interface speeds.
A 15 mm threshold uses the default 50% speed, and the same threshold with a 25%
override scales each role independently. Verify the actual feedrate of Native
extrusion moves in both roles and compare complete G-code for all three cases.
