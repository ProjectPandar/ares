# Writer position after file-start G-code

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) renders the buffered IMEX mode script and then calls `GCode::placeholder_parser_process` for `file_start_gcode` (`src/libslic3r/GCode.cpp:4221–4231`). The parser refreshes its writer variables, validates output vectors, and applies changed positions to the writer and generator cursor (`:5385–5414`). The writer position starts at zero (`GCodeWriter.hpp:203`). The resulting state is visible to subsequent templates and first-layer motion.

## Rust boundary

In `crates/ares-core/src/project_slice/gcode_emit/file_start.rs::append`, refresh the writer variables before rendering the file-start template and apply its outputs with `motion::apply_writer_state`. Use the existing file-start error path for render and validation errors. Keep the file-start placeholder context and the order of IMEX evaluation, template expansion, and output. The earlier acceleration and jerk port deferred this call site because those caches start clear. Here the observed behavior comes from a template assigning the writer position.

## Whole-stream tests

Derive two projects from `tests/parity/no-move-z-lift/kobra3-by-object-stock-hop.3mf`. Both use `file_start_gcode` to emit `G1 X20 Y20 Z8 F9000`. The witness assigns those coordinates to `position` in the same template. The baseline emits two consecutive `G1 Z.2` moves at the first brim approach. Native emits one before `G1 E1 F3600`. The move-only control matches Native throughout.

Qualify Native first under `parity-official` and `parity-seeded`, then compare the complete Ares API and CLI streams with `compare_ordered_bytes_generator_only`. Require the assignment witness to reproduce the baseline difference and match Native after the fix. Include the existing sequential travel and IMEX startup controls.
