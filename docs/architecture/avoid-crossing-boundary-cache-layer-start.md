# Avoid-crossing boundary cache across layer changes

## Decision

The avoid-crossing planner's cached layer boundary survives from the previous
layer into layer-start travel until the object loop reinitializes it. Ares must
not clear `EmitState::avoid_boundary` in `begin_layer`.

## Upstream boundary lifecycle

- `GCode::process_layer` selects `m_layer = &layer` (`GCode.cpp:6735`), then
  calls the wipe-tower tool change before the per-instance object loop
  (`GCode.cpp:7539`). `append_tcr` arms `use_external_mp_once` for the
  layer-start tower travel (`GCode.cpp:1154-1156`).
- `AvoidCrossingPerimeters::init_layer` runs only inside the instance loop
  (`GCode.cpp:7632`) and after support restores the object layer
  (`GCode.cpp:7863-7866`). It clears `m_internal` and `m_external` and rebuilds
  `m_lslices_offset` for the new layer.
- Therefore the layer-start tower travel still sees the previous layer's
  boundary cache. `AvoidCrossingPerimeters::travel_to` reuses `m_external`
  while its bbox contains the travel endpoints (`AvoidCrossingPerimeters.cpp:
  1289-1299`); only a miss rebuilds `get_boundary_external` for the current
  layer.

## Ares implementation

`begin_layer` in `motion/state/layer.rs` cleared `state.avoid_boundary` at the
start of every layer, before the layer-start tower travel. That made the travel
route against the new layer's holes instead of the cached previous-layer
boundary. The existing resets in `layers/tool_entry.rs` and
`layers/support_entry.rs` correspond to the upstream `init_layer` calls at
`GCode.cpp:7632` and `7866` and remain in place.

Witness: `summary/wipe-tower.3mf` at `layer_height=0.125`,
`initial_layer_print_height=0.225`, support tree, `reduce_crossing_wall=1`.
The first layer-start travel at Z0.35 used the layer-0 external boundary in
Native and the layer-1 boundary in Ares; the same cache reuse also covers the
`xplorer-away.3mf` seed cases at their layer-start travels.
