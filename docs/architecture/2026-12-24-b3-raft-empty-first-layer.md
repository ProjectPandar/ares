# B3: raft with an empty first layer is refused at layer collection

## OrcaSlicer boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`),
`src/libslic3r/GCode.cpp:2314-2402`:

- `GCode::collect_layers_to_print(const PrintObject&, bool skip_empty_first_layer)`
  pairs object layers, support layers (raft layers are support layers here) and
  belt brim bands in ascending Z (`:2340-2384`), pushes the first
  `LayerToPrint`, then computes `has_extrusions` from object-layer extrusions,
  support-layer extrusions and brim-band fills (`:2386-2388`).
- Immediately after pushing the first layer (`:2399-2401`), when
  `layers_to_print.size() == 1u`, `!has_extrusions` and
  `!skip_empty_first_layer`, it throws
  `SlicingError("One object has an empty first layer and can't be printed. Please Cut the bottom or enable supports.")`
  with the object id. Belt printers pass `skip_empty_first_layer` true
  (`GCode.cpp:2507`, `Print.cpp:3614`).
- This check runs before the layer-gap warning ranges and before the print's
  merged layer ordering / M73 counts consume the collected layers.

Included: the per-object first-layer extrusion check at collection time,
including raft support layers that have no materialized entities. Deferred:
the remaining gap warnings and belt layer dropping, unchanged.

## Rust boundary

- `crates/ares-core/src/project_slice/gcode_emit/layers/raft_schedule.rs:102-106`
  builds `layers[object]` with `filter_map(materialize_layer)`, dropping empty
  raft layers while `entries`/`plans` keep every layer. That breaks the
  `[object][raft_layer]` index contract used by counts and the first-layer
  check, and hides an empty raft layer's absence of extrusions. Materialize
  every planned layer (empty island list when no entities) so the layers keep
  their plan index.
- `crates/ares-core/src/project_slice/gcode_emit/layers/schedule.rs:150`
  calls `object_counts::count` before the first-layer check at `:238-273`, and
  the check indexes `raft.layers[object][layer]`, panicking first on the
  empty materialized raft vector (`object_counts.rs:76`). Move the first-layer
  collection check into `empty_layers` and call it after `merged` is collected
  but before `object_counts::count` and `empty_layers::collect`; return the
  existing typed `EmptyFirstLayers` error with the same Native message.
- `crates/ares-core/src/project_slice/gcode_emit/layers/schedule/empty_layers.rs`
  owns `first_layer_error` and now also the collection-order check
  `check_first_layers`.

## Verification

New Native-backed parity case in
`crates/ares-cli/tests/orca_parity/sweep_parity/b3_raft_empty_first.rs` slices
`flsun_T1_buildplate_model.stl` at scale 0.25 with the stock A1 mini 0.2
nozzle profile and `raft_layers=2` in both lanes. Native exits 156 with
`One object has an empty first layer and can't be printed. Please Cut the
bottom or enable supports.` and only `result.json`; Ares must match the exit,
stdout, stderr and complete report instead of panicking.
