# Filament context for file start and sequential restart

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) expands `file_start_gcode` with the export's initial logical filament and `printing_by_object_gcode` with the incoming object's initial logical filament (`GCode.cpp:4226–4231,4656–4660,4697–4701`). Unindexed legacy vectors such as `[filament_colour]` use the filament passed to the parser (`PlaceholderParser.cpp:1037–1077`). The two hooks currently use a renderer that defaults to index 0.

In `file_start.rs::append`, use the initial logical filament from `state.initial_filaments`, as machine start does. In `layers/transition.rs::restart_object`, use `Transition::initial_extruder`, which is already used for the incoming object's temperature setup. Pass each index to `template::render_for_filament`. Preserve writer-state refresh and write-back, IMEX script ordering, and the sequential travel and temperature behavior.

## Whole-stream parity

Derive two pairs from `tests/parity/no-move-z-lift/by-object-changed-tool.3mf`, a Snapmaker J1 project with independent tools and the prime tower disabled. Keep the original tool handoff for the restart pair. For the file-start pair, assign both objects to filament 1 so that it is the initial filament. In each pair, emit the same comment from the target hook, using `[filament_colour]` in the witness and `{filament_colour[1]}` in the control.

Native renders `#307CC0` at both hooks. Both controls match the complete Native streams. Require the legacy witnesses to match through Ares API and CLI using `golden::compare_ordered_bytes_generator_only` in `parity-official` and `parity-seeded`. The separate `filament_start_gcode` path is unchanged.
