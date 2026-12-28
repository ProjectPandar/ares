# Hilbert first-layer change-layer retraction suppression parity

## Upstream boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`):

- `src/libslic3r/GCode.cpp:6732–6735` (`GCode::process_layer`): calls `this->change_layer(print_z)` before advancing `m_layer = &layer`, so `this->on_first_layer()` (`src/libslic3r/GCode.hpp:991`) remains `true` throughout the layer `0 -> 1` transition.
- `src/libslic3r/GCode.cpp:8466–8470` (`GCode::change_layer`): when `retract_when_changing_layer && m_writer.will_move_z(z)`, calls `this->retract(...)`.
- `src/libslic3r/GCode.cpp:10845–10864` (`GCode::_retract`): runs wipe if eligible, then guards the final `m_writer.retract()` with `(!this->on_first_layer() || this->config().bottom_surface_pattern != InfillPattern::ipHilbertCurve)` before running `m_writer.reset_e()` and lift scheduling.

## Ares destination boundary

- `crates/ares-core/src/project_slice/gcode_emit/motion/travel.rs` (`flush_pending_retract_wipe`, `flush_pending_retract_lift`):
  - Compute `suppressed_tail = state.on_first_layer && state.options.bottom_surface_pattern_hilbert` to match the four existing travel/toolchange retract entry points in `travel.rs`.
  - Pass `suppressed_tail` to `wipe_sequence::retract_and_wipe_impl` instead of calling `retract_and_wipe` unconditionally.
  - When `suppressed_tail` is true, skip the unconditional `restart_extra` overwrite, derive `state.extruder.retracted` from `state.extruder.retracted_amount > 0.0`, and prevent `flush_pending_retract_lift` from overwriting `restart_extra` or forcing `state.extruder.retracted = true` while still scheduling the deferred lift.

## Included and deferred behavior

- Included: `GCode::change_layer` retraction suppression on the layer `0 -> 1` transition when `bottom_surface_pattern = hilbertcurve` and `retract_when_changing_layer = 1`, for both wipe and non-wipe configurations.
- Deferred: no change to layer-0 start retraction (`m_layer == nullptr` upstream so `on_first_layer()` is `false`) or to non-Hilbert `change_layer` paths.

## Verification

Add a CLI parity test in `crates/ares-cli/tests/orca_parity/sweep_parity/hilbert_change_layer_retract.rs` slicing `tests/parity/pragostroj-tree-hole-propagation/feature-plate.stl` with `bottom_surface_pattern = hilbertcurve`. Verify RED before the fix and GREEN after the fix in both `official` and `seeded` Native 2.5.0 lanes.
