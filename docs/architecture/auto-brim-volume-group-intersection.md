# Volume groups for automatic brim

## Upstream boundary

Pinned OrcaSlicer revision: `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

`src/libslic3r/PrintObjectSlice.cpp:557-577`, `doesVolumeIntersect`: two model-part volumes
belong to the same first-layer volume group when their slices overlap on any layer, or on
an adjacent layer (`i` against `i`, `i + 1`, and `i - 1`). Both volumes must have the same
number of layers. The check runs on slices offset by the `+0.05 mm` safety offset
(`:580-609`) and uses per-layer bounding boxes before the overlap test. The test itself is
`overlaps(ExPolygons, ExPolygons)` (`ExPolygon.cpp:164-201`): for each pair,
`intersection_pl(to_polylines(other), *this)` is non-empty, or `other.contains(first contour
point of this)`. That is not an area test: touching outlines and containment at the border
differ from `intersection_ex`.

`PrintObjectSlice.cpp:580-663`, `groupingVolumes`: simplifies every volume slice, offsets
every layer by `+0.05 mm`, runs the union-find with `doesVolumeIntersect`, and builds each
group's first-layer slices from `slices[firstLayerReplacedBy]`, unioned and contracted by
the offset. `:695-739`, `reGroupingLayerPolygons`, replaces each group's slices with the
first-layer `lslices` assigned to the group with the smallest difference area.

`Brim.cpp:529-576` consumes `firstLayerObjGroups()`. In `auto_brim` mode each group gets
its own `configBrimWidthByVolumeGroups` width (`:301-347`); a wrong split changes the
width, and with it whether a brim is printed at all.

## Rust destination

Ares ports the grouping in `project_slice/gcode_emit/brim/groups.rs::group_volume_slices`.
It previously received only the first layer of each volume, so volumes that are disjoint
on layer 0 but touch on an upper layer were kept apart. Native merges them, computes the
automatic width over the merged group, and prints no brim; Ares kept the small upper-touching
part separate and printed a brim around it.

- `project_slice/region_slices.rs`: keep every layer of each `ModelPart` in the retained
  `PostRegionPrintObject::volume_slices` only when the object has at least two model parts.
  A single model part cannot change the grouping, so it keeps layer 0 only; negative and
  other volume types keep layer 0 because only negative volumes use their first-layer slices.
- `project_slice/compensation.rs`: `RawBrimVolume` carries those layers instead of
  `first_layer`; `PostCompensationPrintObject::volume_slices` passes them to brim generation.
  The first-layer groups are computed once at the end of compensation (`PrintObjectSlice.cpp:942`
  does this once during `PrintObject::slice`) and stored on the object; capture and brim read
  the same cached groups, so the grouping is not computed twice.
- `project_slice/gcode_emit/brim/groups.rs` and `brim/groups/intersection.rs`: borrow the
  retained slices, simplify and offset every retained layer in parallel (`par_iter` when the
  `parallel` feature is enabled and the target is not WASM, matching the surrounding ports of
  upstream `parallel_for`), prefilter with per-layer bounding boxes, and call
  `support_material::overhangs::overlaps` (the existing `ExPolygon.cpp:164` port) with the
  upstream argument order for all layers plus the adjacent layer indices. The group's
  first-layer slices, negative volume subtraction and `reGroupingLayerPolygons` stay on the
  first layer as before. Negative first-layer slices are borrowed as sliced, without
  `Douglas-Peucker`; only the difference result is simplified, as in `applyNegtiveVolumes`
  (`PrintObjectSlice.cpp:676-693`). `brim/auto.rs` keeps the hole and island forbidden masks
  from `Brim.cpp:609-615` even when an automatic group's width rounds to zero.

## Included and deferred behavior

Included: all-layer volume intersection for automatic brim groups, the `ExPolygon::overlaps`
border and containment rules, single-part retention and parallel layer preparation, one
group computation per object, and the hole forbidden mask for zero-width auto groups. The
first-layer slices used for brim geometry, negative volumes, and the group width formula are
unchanged.

Deferred: `firstLayerReplacedBy` remains zero, as before; the repair path that replaces a
missing first layer is not part of this correction.

## Verification

Complete output against Native for a two-part object whose second part has a small bottom
face and a top that touches the first part only above the first layer, with equal nozzles
and with a different nozzle and map; corner gaps of `0.1 mm` on the first layer or only on
upper layers; one part inside a hole of the other; and three parts where A touches B and B
touches C only on upper layers, in every part order. Controls: `brim_type = outer_only`
(both print a brim), a part separated from the first on every layer (both print a brim), a
raft (neither prints one), by-object printing, multiple instances, a gap one scaled unit
smaller or larger, a part completely inside the other, a part with an empty first layer, and
modifier, support blocker and negative volumes (not affected), and a cube with a many-segment
negative cylinder through the bottom face under automatic and outer brim.
