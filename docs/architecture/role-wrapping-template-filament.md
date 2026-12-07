# Active filament in role and wrapping G-code

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) passes the writer's active logical filament to `placeholder_parser_process` for the machine, filament, and process extrusion-role scripts and for `wrapping_detection_gcode` (`GCode.cpp:9813–9835,7425–7434`). `PlaceholderParser.cpp:1037–1077` uses this argument as the default index when expanding a legacy vector placeholder such as `[filament_colour]`.

In `motion/path/role_change.rs::emit` and `layers/wrapping.rs::emit`, pass the active logical filament to `template::render_for_filament`. Keep the writer-state refresh and write-back around each expansion in their existing order. The wrapping script runs before the pending tool selection, so the writer's current filament owns the expansion.

## Whole-stream parity

Derive four projects from `tests/parity/no-move-z-lift/by-layer-two-tools.3mf`, which uses two independent tools and has the prime tower disabled. Assign distinct filament colors and place the same body comment in the machine role-change script or the enabled wrapping script. For each site, use `[filament_colour]` in the witness and `{filament_colour[current_extruder]}` in the control.

Native renders `#DDAAAA` with filament 0 active and `#AACCDD` with filament 1 active. The explicit-index control matches throughout. Require the legacy expansion to match both selections in the complete API and CLI streams using `golden::compare_ordered_bytes_generator_only` in `parity-official` and `parity-seeded`.
