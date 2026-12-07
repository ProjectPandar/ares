# Writer state after plate-height custom G-code

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) emits plate-height events through `ProcessLayer::emit_custom_gcode_per_print_z` (`src/libslic3r/GCode.cpp:5697–5781,6969–6972`). The pause and template events call `GCode::placeholder_parser_process` at `:5763` and `:5769`. The parser validates the output vectors and writes changed values to the writer and generator (`:5385–5414`). The next deferred lift uses the writer's live Z (`GCodeWriter.cpp:1003–1009`).

## Rust boundary

Apply `motion::apply_writer_state` after a successful render in `crates/ares-core/src/project_slice/gcode_emit/layers/custom_gcode.rs::render`, using the same path as the sequential object-change template. The helper validates output vectors, invalidates motion caches, and applies changed writer position and extrusion state. Send validation errors through the existing template failure path. The pause and template events share this renderer. Raw event payloads bypass the template parser. The event order, tags, and line breaks follow the existing emitter.

## Whole-stream tests

Derive two pairs of Ender-3 projects from `tests/parity/plate-custom-gcode-emission/{template,pause}.3mf`. The active template in each project emits `G1 Z8 F9000` and a comment. Each witness adds `{position[2] = 8}` in the template. The corresponding control emits the same text without assigning the writer position.

| Event | Native lift with assignment | Baseline lift with assignment |
| --- | --- | --- |
| `template_custom_gcode` | Z8.4 | Z1.8 |
| `machine_pause_gcode` | Z8.4 | Z1 |

Qualify Native first and compare the full streams from Native, Ares API, and Ares CLI with `compare_ordered_bytes_generator_only` in both CI profiles. Expect each control to match throughout and each assignment witness to match after the fix. Run the existing plate-height event tests and sequential origin and template controls in both profiles.
