# Slicedata ironing fills follow the `make_fills` order

## Upstream source boundary

- `PrintObject.cpp:825-850`: `PrintObject::infill()` runs `make_fills` for all
  layers first; `PrintObject::ironing()` runs `make_ironing` afterwards.
- `Fill.cpp:1529-1537`: at the end of `Layer::make_fills`, each
  `layerm->thin_fills.entities` entry is wrapped into a new
  `ExtrusionEntityCollection` and appended to `layerm->fills.entities`.
- `Fill.cpp:1900-1925`: `Layer::make_ironing` appends each ironing collection
  to `layerm->fills.entities` after the fills and thin-fill copies already
  exist. The ironing path height is
  `ironing_params.height * spacing / nozzle_dmr` (`Fill.cpp:1790-1792,1905`),
  not the layer height.
- `Print.cpp:6227-6245`: slicedata exports `layer_region.fills.entities` in
  that order.

## Ares boundary

- `crates/ares-core/src/project_slice/extrusion_islands.rs::assign_layer`
  assigned `source_order` from `LayerFillEntities::collections` (which already
  contains ironing collections appended by `fill_entities::merge_ironing_layer`)
  and then numbered `thin_fills` after all collections. That placed ironing
  collections before the thin-fill copies, opposite to upstream
  `make_fills` -> `make_ironing` order.
- `crates/ares-core/src/project_slice/slicedata/capture/entities.rs` keys
  `fills.entities` by `infill_collections` (`source_order`), so the swapped
  order surfaced as an ironing path (`height` 0.0075, role 8) where Native has
  a gap-fill path (`height` 0.2, role 11) at the same index.
- The fix numbers non-ironing fill collections first, then thin fills, then
  ironing collections (`FillExtrusionCollection::is_ironing` in
  `fill_entities/types.rs`). Geometry, flow values and heights are unchanged.
- G-code emission uses the same fill entities for ordering, and
  `MotionOptions`/`GCode` uses `path.height` for `;HEIGHT:` comments when
  enabled, flow/time cross-section calculations, contour/scarf ratios and
  `calc_max_volumetric_speed` (`GCode.cpp:9520-9572`). For the ironing
  witnesses the values are unchanged; the regression test compares normalized
  G-code with Native so emission stays identical.
