# C9: first-layer center includes support-only bed coverage

## OrcaSlicer boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`):

- `src/libslic3r/Print.cpp:3197-3238` `get_first_layer_bbox` starts from the
  first object layer's `lslices_bboxes` (empty when only support touches the
  bed), then replaces the box with `firstLayerObjectBrimBoundingBox` when
  `has_brim()` and that box is defined.
- `src/libslic3r/Brim.cpp:963-984` builds `firstLayerObjectBrimBoundingBox`
  from the brim slices, the front support layer's
  `support_fills.polygons_covered_by_spacing()`, and the brim-area map, per
  instance translation.
- `GCode.cpp:3993-4000` merges each object's first-layer bbox into
  `bbox_wo_wt` and sets `first_layer_center_no_wipe_tower` to its center. An
  object whose first layer has no own slices still contributes the brim/support
  box when brim is enabled.

Included: first-layer center calculation does not skip an object whose own
first-layer slices are empty when brim is enabled and support/brim coverage
exists. Deferred: footprint/saved-3MF bounds changes, unchanged.

## Rust boundary

- `crates/ares-core/src/project_slice/gcode_emit/footprint/first_layer.rs:191-280`
  `first_layer_object_center` computes `local` from the object's own first
  slice and `continue`s when it is `None`, discarding the support-spacing and
  brim-area bounds that upstream merges. It should merge those inputs even
  when `local` is absent, keeping the existing first-copy default without brim
  and all-crossing behavior with brim.

## Verification

New Native-backed parity case in
`crates/ares-cli/tests/orca_parity/sweep_parity/c9_first_layer_center.rs`
slices the bundled `Voron_250_build_plate.stl` at scale 0.264 with the stock
BBL A1 mini 0.2 nozzle profile, `enable_support=1`, `support_type=tree(auto)`
and `brim_width=5` in both lanes and compares complete G-code and reports
against Native. Before this change each layer's safe position uses Y0 instead
of Native's support/brim center.
