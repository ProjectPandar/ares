# Belt G-code preview tilt and prepare-stage Z

## Source boundary

OrcaSlicer v2.5.0 `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`,
`src/libslic3r/GCode/GCodeProcessor.cpp:4465-4482,7569-7571` and
`src/libslic3r/GCode/GCodeProcessor.hpp:369-371`.

`GCodeProcessor::process_tags` tracks `m_in_config_block`:

- `; CONFIG_BLOCK_START` sets it true and returns (`:4465-4468`);
- `; CONFIG_BLOCK_END` clears it and returns (`:4469-4472`);
- outside the config block, a comment starting with ` belt_slice_rotation_angle = `
  parses `comment.substr(29)` as a float and stores its absolute value in
  `GCodeProcessorResult::belt_tilt_angle` (`:4478-4482`). A parse error leaves the
  value unchanged.

The config block repeats the key for every printer, so the block check keeps
non-belt files from setting a tilt.

`GCodeProcessor::store_move_vertex` uses that value for `store_z` (`:7569-7571`):
startup custom G-code is pinned to `m_first_layer_height` only when
`m_processing_start_custom_gcode` is true and `belt_tilt_angle == 0.f`; otherwise
it stores `m_end_position[Z] - m_z_offset`. On a tilted belt the prepare-stage
moves keep their explicit Z, which the designed-view back-transform needs to
place them correctly.

## Rust destination

- `crates/ares-core/src/gcode_processor.rs`: add `GCodeProcessorResult::belt_tilt_angle`.
- `crates/ares-core/src/project_slice/gcode_emit/processor/moves.rs`:
  `MoveRecorder` tracks `belt_tilt_angle` and `in_config_block`; `store` applies
  the same `processing_start_custom_gcode && belt_tilt_angle == 0.0` condition;
  `finish` copies the tilt into the result.
- `crates/ares-core/src/project_slice/gcode_emit/processor/moves/tags.rs`:
  `MoveRecorder::tag` recognizes config-block comments and the header tilt.
- `crates/ares-core/src/project_slice/gcode_emit/processor/moves/timing.rs`:
  initializes the two recorder fields.

The existing recorder is a partial port of `GCodeProcessor::process_tags` and
`store_move_vertex`; this slice adds the cited state without changing other tags
or motion handling.

## Included and deferred behavior

Included: header `belt_slice_rotation_angle` absolute value outside the config
block, config-block tracking, recorded `belt_tilt_angle`, and prepare-stage Z on
tilted belts.

Deferred: belt `;Z:` layer tags, `MoveVertex::print_z`,
`machine_frame_transform_active`, G92 Z `belt_z_origin`, `belt_printer` config
retention (`m_belt_render_config`), ObjectMass belt extents and
`m_belt_linear`, and the GCodeViewer designed-view back-transform.

## Behavior check

`crates/ares-cli/tests/orca_parity/belt_print/preview_state.rs` slices the
unmodified `tests/parity/belt-placement/along.3mf` (SHA-256
`8f5591e9212864f0e85d66d1c7590fa8ab226c2641af27d3235429d743b4e3b6`) with the
pinned Native CLI and runs `--preheat-duration-oracle` on its belt G-code. It
compares the Native ordered moves and converted vertices with
`ares_core::gcode_processor::process_gcode` and `ares_vgcode::convert` in move
identity, position bits, and Normal duration bits. The G-code header carries
`; belt_slice_rotation_angle = 45.0` before `; CONFIG_BLOCK_START`, and the
config block repeats `; belt_slice_rotation_angle = 45`.
