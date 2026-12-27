# Spiral-Vase First-Layer Brim Gate Uses Settings, Not Generated Brim

## Upstream boundary

All line references are to OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`):

- `src/libslic3r/GCode.cpp:6656-6670` (`GCode::process_layer`): the spiral
  layer predicate uses `(layer.id() > 0 || !print.has_brim())`. For layer 0,
  the first layer is excluded from the spiral filter whenever
  `Print::has_brim()` is true.
- `src/libslic3r/Print.cpp:852-855` (`Print::has_brim`): returns true when
  any print object satisfies `PrintObject::has_brim()`.
- `src/libslic3r/Print.hpp:419-423` (`PrintObject::has_brim`): evaluates only
  settings/model state — `brim_type != NoBrim && brim_width > 0`, or
  `AutoBrim`, or painted brim points — and excludes objects with a raft. It
  does not inspect whether brim geometry was actually generated.
- `src/libslic3r/GCode/SpiralVase.cpp:120-141,192-216`: the first layer's
  spiral-enable state also drives `m_transition_layer` for the next spiral
  body layer, so a wrongly enabled layer 0 changes later-layer starting flow
  and seam-gap/closing geometry.

## Ares destination boundary

- `crates/ares-core/src/project_slice/gcode_emit/layers.rs`: currently passes
  `brim.iter().any(Option::is_some)` (the generated `BrimPlan` presence) to
  `SpiralVaseFilter::from_traversal`. Replace it with the settings-based
  `Print::has_brim()` predicate: any resolved print object for which
  `project::effective_config::usage::has_brim(&object.object,
  source_object.has_brim_points())` is true.
- `crates/ares-core/src/project_slice/gcode_emit/spiral_vase.rs`: the existing
  `layer_index == 0 && self.has_brim` gate remains, now receiving the
  settings-derived value. This also restores the next-layer spiral
  `transition_in` flow ramp and seam-gap closing move.

## Included vs deferred and excluded behavior

- **Included**:
  - First-layer spiral disablement for settings that request a brim even when
    no brim geometry is emitted (`inner_only` on parts without holes,
    collapsed-inset/concave/narrow-neck/positive-gap/two-holes shapes,
    `brim-consumes-efc-region-polygons`, `automatic-inner-brim-ears`,
    `outer-inner-brim`), plus the resulting layer-1+ spiral flow ramp and
    seam-gap closing moves.
- **Deferred / excluded**:
  - Toolchange-layer spiral disablement is documented separately in
    `spiral-toolchange-layer-disable.md`.
  - Settings-block insertion of normalized spiral options is owned by the
    W37 normalization branch.
