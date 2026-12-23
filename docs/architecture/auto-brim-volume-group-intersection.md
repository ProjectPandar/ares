# Volume groups for automatic brim

## Upstream boundary

Pinned OrcaSlicer revision: `345efec64c7b95a05ce5cf96df0dde66a158835c`.

`src/libslic3r/PrintObjectSlice.cpp:557-577`, `doesVolumeIntersect`: two model-part volumes
belong to the same first-layer volume group when their slices overlap on any layer, or on
an adjacent layer (`i` against `i`, `i + 1`, and `i - 1`). Both volumes must have the same
number of layers. The check runs on slices offset by the `+0.05 mm` safety offset
(`:580-609`) and uses per-layer bounding boxes before the Clipper test.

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
  `PostRegionPrintObject::volume_slices` instead of layer 0 only. Other volume types keep
  only layer 0 because only negative volumes use their first-layer slices.
- `project_slice/compensation.rs`: `RawBrimVolume` carries those layers instead of
  `first_layer`; `PostCompensationPrintObject::volume_slices` passes them to brim generation.
- `project_slice/gcode_emit/brim/groups.rs`: simplify and offset every retained layer,
  prefilter with per-layer bounding boxes, and test all layers plus the adjacent layer
  indices for each pair of model-part volumes. The group's first-layer slices, negative
  volume subtraction and `reGroupingLayerPolygons` stay on the first layer as before.

## Included and deferred behavior

Included: all-layer volume intersection for automatic brim groups, for equal and different
nozzles, by-object printing, multiple instances and three parts. The first-layer slices
used for brim geometry, negative volumes, and the group width formula are unchanged.

Deferred: `firstLayerReplacedBy` remains zero, as before; the repair path that replaces a
missing first layer is not part of this correction.

## Verification

Complete output against Native for a two-part object whose second part has a small bottom
face and a top that touches the first part only above the first layer, with equal nozzles
and with a different nozzle and map. Controls: `brim_type = outer_only` (both print a
brim), a part separated from the first on every layer (both print a brim), a raft (neither
prints one), by-object printing, multiple instances, three parts, and modifier, support
blocker and negative volumes (not affected).
