# C4: closed gap-fill loops are loops during entity chaining

## OrcaSlicer boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`),
`src/libslic3r/ShortestPath.cpp:1417-1469`:

- `chain_extrusion_entities_impl` builds the reversal constraint as
  `could_reverse = ee->is_loop() || ee->can_reverse()` (`:1429-1431`), so an
  `ExtrusionLoop` is reversible for the greedy/exact chain optimization even
  when its own `can_reverse()` is false.
- After the optional exact/local search, every loop segment is forced to
  `segment.second = false` because a loop's start equals its end
  (`:1458-1464`).
- The ordered entity then retains its original loop orientation instead of
  being reversed by the chain.

Included: `is_loop` propagation for variable-width gap-fill loops through the
fill entity and island-print wrappers used by chaining. Deferred: path
reversal and ordering changes outside loop classification, unchanged.

## Rust boundary

- `crates/ares-core/src/project_slice/perimeters/classic/shortest_path/entity_chain.rs`
  defines `ChainEntity::is_loop` default false; `FillExtrusionEntity` and
  `GapFillEntity::Loop` never override it, so closed gap-fill loops have
  `can_reverse == false` and are treated as paths during chaining.
- `crates/ares-core/src/project_slice/island_print_order.rs` `IslandPrintEntity`
  also lacks `is_loop` delegation, so infill gap loops lose the same property
  inside island entity ordering.
- Override `is_loop` for `FillExtrusionEntity::VariableWidth(GapFillEntity::Loop(_))`
  and `GapFillEntity::Loop(_)`, and delegate from `IslandPrintEntity` for its
  `Fill` and `Thin` infill variants.

## Verification

New Native-backed parity case in
`crates/ares-cli/tests/orca_parity/sweep_parity/c4_gap_fill_loop.rs` slices the bundled `OrcaPlug_v2.drc` with the stock BBL X1 Carbon 0.4
nozzle / 0.20mm Standard / Bambu PLA Basic profiles and `resolution=0.05`,
`wipe=0` in both lanes and compares complete G-code and
reports against Native. Before this change the closed gap-fill loops are
ordered as ordinary paths and the output differs from Native.
