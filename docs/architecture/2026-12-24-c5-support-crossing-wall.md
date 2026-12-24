# C5: support layers use the inside crossing-perimeter route

## OrcaSlicer boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`),
`src/libslic3r/GCode/AvoidCrossingPerimeters.cpp`:

- `travel_to` (`:1255-1275`) detects `is_support_layer =
  dynamic_cast<const SupportLayer *>(gcodegen.layer()) != nullptr` and enters
  the internal route whenever `!use_external && is_support_layer`, regardless
  of support type, raft presence or a paired object layer. The safe-zone
  containment check applies only to non-support layers; `use_external` takes
  the external branch without the safe-zone early-out.
- `get_boundary` (`:1099-1134`) unions `inner_offset(layer.lslices, 1.5 *
  perimeter_spacing)` with `inner_offset(layer_below->lslices, ...)` for a
  support layer, where `layer_below = get_first_layer_bellow_printz(layer.print_z,
  EPSILON)`. Normal support layers have empty `lslices`; tree support layers
  carry their support slices. Top-fill subtraction remains unchanged.
- `get_boundary_external` (`:1152-1182`) also adds the layer-below object
  holes when the active layer is a support layer.
- `avoid_perimeters_inner` (`:587, :614`) computes its closest-line and
  intersection-extension radii from `get_perimeter_spacing(layer)` of the
  current `gcodegen.layer()`, not from the spacing stored when a cached
  boundary was built. After a support layer, a cached support boundary is
  routed with the object layer's perimeter spacing.

Included: all support layers use the internal route with the regionless
support perimeter spacing, skip the object safe-zone gate, build the support
boundary from the support layer slices plus the layer below's object slices,
and route with the current layer's perimeter spacing. Deferred: routing
algorithm changes, unchanged.

## Rust boundary

- `crates/ares-core/src/project_slice/gcode_emit/layers/support_entry.rs`
  only set `normal_support_below` for an unpaired normal-support layer without
  raft on non-belt printers, and used the paired object layer's slices as
  `geometry.layer_slices`. Always compute the layer-below object slices for a
  support layer when `reduce_crossing_wall` is active, and override the
  support geometry's `layer_slices` with the support layer's own `slices`.
- `crates/ares-core/src/project_slice/gcode_emit/motion/path/avoid_crossing.rs`
  treated a present layer-below marker as `is_support_layer` when deciding the
  internal route; match upstream's support/safe-zone/external branch exactly.
  Its router also passed the cached boundary's spacing instead of the current
  layer's perimeter spacing to `avoid_perimeters`; pass the current support
  default spacing or object `perimeter_spacing` (scaled).

## Verification

New Native-backed parity case in
`crates/ares-cli/tests/orca_parity/sweep_parity/c5_support_crossing.rs`
slices the bundled `OrcaCube_v2.drc` with the stock Elegoo Centauri Carbon 0.4 nozzle profile,
`enable_support=1`, `support_type=normal(auto)`,
`reduce_crossing_wall=1` and `fan_speedup_time=0` (isolating the separate
cooling-flush cause) in both lanes and compares complete G-code and reports
against Native. Before this change support travel avoids the inside route and
differs from Native.
