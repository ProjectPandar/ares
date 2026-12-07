# Writer state after the sequential object-change template

In OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`), `src/libslic3r/GCode.cpp:4697–4706` expands `printing_by_object_gcode` after the origin travel and before restarting layer processing. The template can supply the destination of its own move through the writable `position` vector. Ares currently renders the move but computes the next approach from the position before the template.

## Upstream boundary

`GCode::placeholder_parser_process` (`GCode.cpp:5385–5414`) updates the parser from the writer, renders the template, validates its output vectors, and invalidates the motion caches affected by the emitted commands. It then applies changed output values to the writer. A position change also updates the generator's last point in object coordinates. `GCode.cpp:4698–4706` uses that call at the object restart, followed by the first-layer temperatures, the rendered template, and the cooling reset. A raw move without a `position` assignment leaves the generator position as it was before the template.

## Rust boundary

In `crates/ares-core/src/project_slice/gcode_emit/layers/transition.rs::restart_object`, reuse `motion::apply_writer_state` after a successful render, as the layer template path does. This applies the existing vector validation, motion cache invalidation, and position and extrusion write-back at the restart call site. Use the existing restart template failure path for errors returned by the helper. The next object uses the updated writer and generator state.

This slice covers the one `printing_by_object_gcode` call site. Tool selection, template filament binding, restart temperature selection, origin travel, and other custom G-code sites have separate boundaries.

## Parity

Derive two Kobra 3 projects from `tests/parity/no-move-z-lift/kobra3-by-object-zero-hop.3mf`. Both templates emit `G1 X30 F21000` and an object-index comment. The witness adds `{position[0] = 30}` before the comment. Compare the full Native, Ares API, and Ares CLI streams with `compare_ordered_bytes_generator_only` under `parity-official` and `parity-seeded`.

| Case | Native behavior | Baseline expectation |
| --- | --- | --- |
| X move with assignment | First approach uses `G1 X25.046 Y25.369 Z.2 F21000` | First approach goes to `X20.005 Y25.374` |
| Same X move without assignment | First approach uses `G1 X20.005 Y25.374 Z.2 F21000` | Full stream matches |

Require full Native parity in both cases after the fix. Run the existing sequential clearance, origin travel, and restart temperature tests in both profiles.
