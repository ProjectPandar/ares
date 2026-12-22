# combine_infill: empty region-layer slots are empty surface sets

## Upstream boundary

`PrintObject::combine_infill` (`src/libslic3r/PrintObject.cpp:4965-5100`):

- `:4968-4973` runs the pass per printing region, skipping a region only when
  `infill_combination` is false or `sparse_infill_density == 0`.
- `:4975-5017` selects `stInternal`/`stInternalSolid` and builds the
  per-layer combination counts from `m_layers` heights; every planned layer
  participates regardless of how many fill surfaces its region layer holds.
- `:5020-5035` iterates each multi-layer group and initializes `intersection`
  from `layerms.front()->fill_surfaces.filter_by_type(surface_type)`, then
  intersects every later layer's `filter_by_type(...)` result. A layer region
  is a real object even when `fill_surfaces` is empty; `filter_by_type` then
  returns an empty polygon set, the intersection is empty, `:5041-5042`
  continues, and no layer in that group is rewritten. This is ordinary input,
  not an invariant violation.

## Ares destination

`crates/ares-core/src/project_slice/prepare_infill/combine_infill/process.rs`
(`apply`, `layer_configs`, `groups`, `combine_group`, `rewrite_layer`).

Ares represents an empty region-layer slot as `None` in
`PostPerimeterInputPrintObject.records` (`perimeters/context.rs:91-98`) and in
`PreparedSurfaceTypeObject.records` (`surface_type_detection.rs:34-46`).
`layer_configs` currently expects every input slot to be `Some`
(`process.rs:113`), and `combine_group`/`record`/`record_mut` expect every
surface slot to be `Some` (`:211-247`, `:300-316`). The RatRig V-Core 4 IDEX
0.4 overhang preset produces an empty region-layer slot, so slicing panics at
`process.rs:113` instead of leaving the empty-surface group untouched.

## Included

- A `None` input slot is an empty surface set: its grouping metadata
  (`active`, layer id/height, maximum height) comes from the region options
  and planned layer at the aligned region/layer index, and its surface
  intersection contribution is empty.
- A group containing any `None` surface slot has an empty intersection and is
  skipped without rewriting any member, matching `:5032-5042`.
- Fully populated groups keep the existing surface-kind filtering, intersection,
  clearance, thickness/layer-count marking and rewrite behavior byte-for-byte.

## Deferred

No change to grouping arithmetic, maximum-height selection, area-threshold
semantics, clearance offsets, geometry kernels, or G-code emission. No new
public API or diagnostic channel. This is only the empty-slot boundary port.
