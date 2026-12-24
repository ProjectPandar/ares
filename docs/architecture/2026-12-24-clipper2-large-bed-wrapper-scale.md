# Clipper2 large-bed wrapper scale

Status: Accepted. Upstream boundary: `ClipperUtils.cpp`, `ClipperUtils.hpp`,
`AABBTreeIndirect.hpp`, and `libslic3r.h` at the pinned OrcaSlicer v2.5.0 tree
(`345efec64c7b95a05ce5cf96df0dde66a158835c`).

## Upstream contract

`libslic3r.h:109` defines `SCALED_EPSILON` as `scale_(EPSILON)` and `scale_`
(`:94-95`) uses the project scale (`100` normal, `10` when the printable area
exceeds 2147 mm). The C++ Clipper wrappers therefore evaluate epsilon in the
same integer lattice as the geometry:

- `ClipperUtils.cpp:720-785` (`_clipper`, `diff`, `diff_clipped`,
  `intersection`, `intersection_clipped`) inflate subject/clip bounding boxes
  and clip polygons with `SCALED_EPSILON` (`:736,738,741,772`).
- `ClipperUtils.cpp:975-993` (`clipper_ex_by_piece`) inflates each tile bbox
  with `SCALED_EPSILON`; `:1256-1257` (`c2_attach_stray_holes`) prunes candidate
  parents with `SCALED_EPSILON`; `:1454` (offset miter assertion) and `:1571`
  (`variable_offset`) use the same lattice.
- `AABBTreeIndirect.hpp:231-237::BoundingBoxWrapper` inflates each bbox by
  `Point(SCALED_EPSILON, SCALED_EPSILON)`: `100` units at normal scale, `10`
  units at large-printer scale.
- `ClipperUtils.cpp:c2_to_expolygons`, `c2_offset_expolygons`, `offset2_ex` and
  `variable_offset` convert the Clipper2 integer tree back to points with the
  same scale that loaded the geometry; stray-hole attachment and outside-in
  traversal use that scale's epsilon.

The deferred inventory is the table in
`docs/architecture/clipper2-pure-rust-strategy.md:180-200`; its normal-only
conversion points are the exact sites this slice replaces. No coordinate
inference, global state, implicit Normal default, `Option` scale, or widened
tolerance is allowed.

## Ares destination

Thread the explicit `CoordinateScale` already carried by
`project_slice/state.rs`/the slicing traversal (from
`CoordinateScale::from_printable_area`) through:

1. `geometry/clipper/boolean_ex.rs`: `run`, `run_paths`, `run_polygons`,
   `difference_ex_refs`, `intersection_ex_refs*`, `union_expolygons`,
   `intersection_polygons_ex`, safety-offset variants, and `union_safety_offset_ex`
   pass the caller's scale to `PolyTree::into_expolygons` and the matching
   bbox/epsilon helpers.
2. `geometry/clipper/offset/expolygon.rs` (`offset_expolygon`,
   `offset_expolygons`, `offset2_ex`, `opening_ex`, `closing_ex`) and
   `geometry/clipper/variable_offset.rs::variable_offset_inner_ex` pass the
   scale to tree conversion and outside-in/stray-hole attachment.
3. `geometry/clipper/polytree.rs::union_ex` plus no-scale callers
   `project_slice/prepare_infill/external_surfaces/merge_bridges.rs::merge_bridges`,
   `project_slice/raft/fills.rs::closing_polygons`, and
   `project_slice/prepare_infill/surface_type_detection/geometry.rs::opening`
   take/forward the explicit scale from their callers.

The conversion functions become explicit-scale-only (no default Normal
argument). Each stacked slice keeps changed `.rs` files <=400 lines and adds no
new public export API beyond the existing geometry entry points.

## Included / deferred

- Included: explicit scale through all deferred table conversion points;
  `SCALED_EPSILON`-equivalent inflation at the bbox/stray-hole sites using the
  same `CoordinateScale`; large-bed witness `mk4-stock.3mf` with
  `--printable-area 0x0,3000x0,3000x3000,0x3000` and default-bed control.
- Deferred: `AABBTreeIndirect.hpp:237` centroid typo fix
  (`geometry/region_expansion/wave_seeds/aabb.rs::Item::centroid`) remains its
  own item; no new Clipper2 engine changes.
