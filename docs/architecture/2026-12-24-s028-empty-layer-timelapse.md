# S028: layer-end timelapse on empty layers

## OrcaSlicer boundary

- `src/libslic3r/GCode.cpp:8193-8227`: every `process_layer` chunk runs the
  layer-end timelapse fallback and retraction tail, even when the chunk has no
  object or support entries.
- `src/libslic3r/GCode.cpp:5527-5546`: the traditional layer-end block emits
  the retraction/lift and timelapse template after the chunk's last entry.

## Rust boundary

- `crates/ares-core/src/project_slice/gcode_emit/layers/drive.inc`: after all
  tool entries, `layer_end::emit_if_missing` emits the layer-end tail when no
  entry reached it. `EmitState::layer_end_emitted` records whether an entry
  already emitted it, and `boundary::advance_for_layer` resets it per chunk.
- `layers/raft_entry.rs`: raft layers use `layer_end::emit` at group end too
  (`GCode.cpp:8208-8227` runs for raft chunks; the traditional mid-layer
  insert does not run for raft support entries).
- `motion::end_layer_for_timelapse` no longer requires `state.positioned`;
  upstream retracts/lifts after a timelapse template even when the template
  left the writer position unclear.

Verification: `sweep_parity/s028_empty_layer_timelapse.rs` compares the full
S028 row and a raft (`raft_layers=3`, i3, traditional timelapse) case against
Native byte-for-byte, including M73 and time lines.
