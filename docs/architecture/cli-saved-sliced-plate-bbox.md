# Saved sliced export plate bounding boxes

## Boundary

Upstream writes `Metadata/plate_1.json` per plate from
`PlateBBoxData` (`ThumbnailData.hpp:62`, serialized by
`ThumbnailData.cpp:30`): `bbox_all` merges every object's
`PrintObject::get_first_layer_bbox` plus the wipe-tower box
(`OrcaSlicer.cpp:8015-8043`). `get_first_layer_bbox`
(`Print.cpp:3197-3221`) merges the first layer's `lslices_bboxes`,
then — when `has_brim()` (`Print.hpp:419-424`: brim on or auto with
width, no raft) and `make_brim` recorded a defined box — replaces it
with that box. The defined box (`Brim.cpp:963-984`) merges, per
instance: the object's first-layer slices, the front support layer's
`support_fills.polygons_covered_by_spacing()`, and the object's brim
areas.

Ares computes per-object bounds in `export_object_footprint`
(`project_slice/gcode_emit/footprint/first_layer.rs:21`): first-slice
polygons per copy, with a present brim plan's `covered_bounds`
(`gcode_emit/brim/emit.rs:21`) replacing them. The front support
layer's coverage is never merged, so on support-enabled saved slices
where tree support spreads outside the object footprint,
`plate_1.json` `bbox_all` and `bbox_objects[].bbox` (written from
`SlicedArchiveObject.bounds` at `project/export/xml/plate.rs:32-51`)
differ from Native while the G-code matches. The first-layer-center
producer already merges the same support coverage under the same
gate (`first_layer_object_center`, `first_layer.rs:136`); this slice
extends that plumbing to the archive bounds without a second path.

## Included behaviour

- When `has_brim()` holds for an object (the existing
  `supported_brim` predicate, flat plate — `make_brim` returns early
  on belt printers, `Brim.cpp:941-943`, so no defined box exists
  there), the per-object bounds merge, per instance copy:
  the object's first-slice polygons, the front support layer's
  spacing coverage points (the `support_spacing` already collected
  per object by `FirstLayerIslands::collect`), and the brim plan's
  covered bounds when a plan exists. This replaces the current
  brim-override composition, matching the defined-box merge at
  `Brim.cpp:963-984`.
- Without `has_brim()`, bounds are unchanged: first-slice polygons
  per copy (the `lslices_bboxes` default).
- `bbox_all` remains the merge of per-object bounds
  (`OrcaSlicer.cpp:8015-8043` objects part); the wipe-tower entry is
  out of scope (deferred).

## Witnesses

Measured at the premise base in both lanes, Native first; G-code
banner-normalized equal in every cell:

- Bridge control (`tests/parity/saved-sliced-plate-bbox/bridge-support-enabled.3mf`:
  synthetic 30x10 deck plate saved by Native with X1C settings,
  `enable_support=1`, `support_type=tree(auto)`, `brim_type=auto_brim`):
  Native `bbox_all` `[113.0, 118.779821, 143.0, 137.322586]` includes
  tree-support extents; Ares at base writes the object box
  `[113.0, 123.0, 143.0, 133.0]`.
- Wedge control (tracked `x1c-wedge-support-enabled.3mf`): support
  extents inside the footprint; `plate_1.json` already equal and
  must stay equal.

## Deferred

- Wipe-tower `bbox_all`/`bbox_objects` entry
  (`OrcaSlicer.cpp:8023-8041`).
- Multi-copy no-brim rule: upstream's default box uses only the
  first instance (`Print.cpp:3205-3211`); Ares merges all copies.
  Unmeasured; separate probe.
- Painted-brim arm of `has_brim()` (`btPainted` with brim points),
  which `supported_brim` does not carry — same limitation as the
  first-layer-center producer.
