# C10: fan-mover chunks follow cooling-buffer flushes

## OrcaSlicer boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`):

- `src/libslic3r/GCode.cpp:8231` sets
  `result.cooling_buffer_flush = object_layer || raft_layer || last_layer`.
  Support-only layers carry `false`, so `CoolingBuffer::process_layer`
  (`GCode/CoolingBuffer.cpp:340-357`) appends their G-code to its buffer and
  only returns the combined stream when a flushing layer arrives.
- `GCode.cpp:5220-5235` feeds each returned cooling string to
  `FanMover::process_gcode(in, true)`. FanMover sees one stream across all
  accumulated support-only layers and the following flushed layer; buffering
  and fan-speedup insertion therefore operate across that whole stream, not
  separately at each `;LAYER_CHANGE` marker.

Included: fan-mover chunk boundaries follow cooling flush outputs instead of
every layer-change marker. Deferred: fan-mover algorithm changes, unchanged.

## Rust boundary

- `crates/ares-core/src/project_slice/gcode_emit/fan_chunks.rs:44-66`
  splits `LayerChunks` at every `;LAYER_CHANGE` marker and flushes each chunk,
  so support-only layers are flushed separately from the next object layer.
- `crates/ares-core/src/project_slice/gcode_emit/layers/drive.inc` has the
  cooling flush result; record the end of every emitted cooled stream in
  `LayerChunks` and process those cooling-buffer flush intervals as FanMover
  chunks (while still bypassing direct custom-G-code spans).

## Verification

New Native-backed parity case in
`crates/ares-cli/tests/orca_parity/sweep_parity/c10_fan_support_layer.rs`
slices the bundled `Voron_250_build_plate.stl` at scale 0.264 with the stock
Elegoo Centauri Carbon 0.4 nozzle profile and `enable_support=1` in both lanes
and compares complete G-code and reports against Native. Before this change the
fan command is flushed at the support-only layer boundary and differs from
Native.
