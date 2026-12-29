# Precise-Z sliver layers join the prime tower layer below

## Source boundary

OrcaSlicer v2.5.5 (`3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a`):
- `ToolOrdering.cpp:1244-1275` (`135f383e`): tower layers thinner than
  `max(min_layer_height, 1e-3)` join the tower layer below; `LayerTools`
  records `wipe_tower_print_z` and `wipe_tower_layer_ends`, and the finish
  rides on the last joined layer that changes tools (or the last one when
  none does).
- `Print.cpp:5375,5424,5533` plans tower tool changes at
  `wipe_tower_print_z`.
- `GCode.cpp:1170-1177,1515-1521,2112-2135,5193-5219,7464-7467,7530-7565`:
  joined layers continue the same tower layer (`join_layer`), print purges at
  the joined tower layer's z, skip the extra first wall when continuing a
  tower layer, and finish the layer only at `wipe_tower_layer_ends`.

## Rust boundary

- `tool_ordering.rs` / `tool_ordering/partitions.rs`: add `wipe_tower_print_z`,
  `wipe_tower_layer_ends`, `joins_wipe_tower_layer_below()`; compute joined
  tower layers using `calc_min_layer_height`.
- `wipe_tower/planning.rs` and `wipe_tower/type1/planning.rs`: plan at
  `wipe_tower_print_z`.
- `layers/drive.inc`: `join_layer()` vs `next_layer()`, `state.layer_joined`,
  and `finish_layer = last tool && wipe_tower_layer_ends`.
- `wipe_tower/integration.rs`: joined layer state, joined tower z offset, and
  `first_print` preservation across joined layers.
- `wipe_tower/type1/emit.rs`: joined-layer descent deferral/compaction.
- `b8b5b1cc`'s joined branch in `type1/emit.rs` is now active.

## Verification

`crates/ares-cli/tests/orca_parity/precise_z_joined_tower.rs`: rewrites
`bbl-type1-tower/enabled.3mf` to one 10 mm cube and one 5.002 mm cube with
`precise_z_height=1`, `min_layer_height=0.07`, and a type 2 tower, and compares
the set of tower extrusion Z values with official v2.5.5 (base without 135
throws or emits off-layer purges).
