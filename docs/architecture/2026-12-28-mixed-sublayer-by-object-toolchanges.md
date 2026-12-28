# Mixed Sublayer Tool Changes by Object and Wipe Tower Errors (`GCode.cpp:7847`, `1105`, `1673`, `2093`, `2132`, `2158`)

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/GCode.cpp:7843-7847`:
  - Every mixed-sublayer pass at the sub-layer Z sets the flow/height/nominal Z, then calls `set_extruder(extruder_id, default_sub_z)` without `by_object`.
- `OrcaSlicer/src/libslic3r/GCode.cpp:3648`:
  - Sequential by-object prints register only `Print::extruders()` (the region/volume filaments), not the logical mixed slot.
- `OrcaSlicer/src/libslic3r/GCodeWriter.cpp:1678`:
  - `need_toolchange` compares the writer's registered filament id with the requested id; when the mixed slot is the registered one, each component pass changes tool again.
- `OrcaSlicer/src/libslic3r/GCode.cpp:1104-1105`, `1672-1673`, `2092-2093`, `2131-2132`, `2157-2158`:
  - `append_tcr` / `append_tcr2` reject a requested tool different from the wipe tower tool change result with `Error: WipeTowerIntegration::append_tcr was asked to do a toolchange it didn't expect.`.
  - An exhausted tower layer change list raises `Wipe tower generation failed, possibly due to empty first layer.`.

## Ares Destination Boundary

- `crates/ares-core/src/project_slice/gcode_emit/tool_transition.rs`:
  - `set_extruder` keeps the original `need_toolchange` early return.
- `crates/ares-core/src/project_slice/gcode_emit/layers/tool_entry/sublayer.rs`:
  - Before a sublayer pass emits geometry, call `set_extruder(tool, sublayer.print_z)` with the current layer placeholders.
- `crates/ares-core/src/project_slice/gcode_emit/wipe_tower/emit.rs`, `type1/emit.rs`:
  - Validate `new_tool` against the tower result before emitting any tower output.
- `crates/ares-core/src/project_slice/gcode_emit/wipe_tower/integration.rs`, `runtime.rs`, `layers/drive.inc`:
  - Return the original tower slicing errors instead of asserting when a scheduled tower result is missing.

## Included Upstream Behavior

- By-object mixed layers repeat the full tool change at each sublayer Z when the writer's registered filament differs from the component tool; by-layer and already-registered component cases keep a single change.
- Mixed layers with a wipe tower report the original mismatch error instead of panicking, and exhausted tower results report the original generation error.
- The by-object plus wipe tower print-decoding decision remains with TODO 630.

## Deferred Upstream Behavior

- By-object with wipe tower layer-by-layer object ordering (`has_wipe_tower` decision) is owned by TODO 630.
