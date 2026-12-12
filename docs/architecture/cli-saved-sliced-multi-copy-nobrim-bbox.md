# Saved sliced export multi-copy bounding boxes without a brim

## Boundary

Upstream writes `Metadata/plate_1.json` per plate from per-object
`PrintObject::get_first_layer_bbox` (`OrcaSlicer.cpp:8015-8025`).
That function (`Print.cpp:3197-3238`) has two bounds sources:

- the default merges the first layer's `lslices_bboxes` translated by
  the **first instance only** — `instances()[0].shift_without_plate_offset()`
  (`Print.cpp:3205-3211`, commented "only work for object with single
  instance");
- when `has_brim()` (`Print.hpp:419-423`) holds and `make_brim`
  recorded the defined box, that box replaces the default. The defined
  box (`Brim.cpp:963-984`) merges the first layer and the front
  support layer's spacing coverage **per instance** (`Brim.cpp:968-979`).

Belt-brim areas also use only the first instance
(`Print.cpp:3222-3231`).

Ares computes per-object archive bounds in `export_object_footprint`
(`project_slice/gcode_emit/footprint/first_layer.rs:25`): the
first-slice polygons are merged for every copy unconditionally
(`first_layer.rs:58-63`), while the support-spacing merge is gated by
`has_brim` (`first_layer.rs:56,65-71`). Without a brim, a multi-copy
object's `bbox_objects[].bbox` and the plate `bbox_all` (a reduce over
object bounds at `project/export/xml/plate.rs:32-44`) therefore span
all copies where upstream spans only the first. The sibling center
producer already encodes the upstream count rule — all copies when
`has_brim`, else one (`first_layer_object_center`,
`first_layer.rs:200-221`) — the archive path is the odd one out.

## Instance order: `copies[0]` is upstream `instances()[0]`

Upstream groups a model object's printable instances by
XY-zeroed transform in model order: `print_objects_from_model_object`
iterates `model_object.instances` in order, filters printable, zeroes
the XY translation (the shift is kept separately), and appends each
`PrintInstance` to its transform group in iteration order
(`PrintApply.cpp:193-229`, append at `:218`). Within one print object,
`instances()` is therefore model order restricted to the group.

Ares mirrors this in `group_print_object_transforms`: instances are
enumerated in project order, filtered printable, mapped to their
XY-translation-free transform, stably sorted by that transform, and
grouped consecutively (`project/effective_config/grouping.rs:41-67`;
stable `sort_by` at `:54` preserves relative order inside an equal
transform group, so `instance_indices[0]` is the group's first
printable instance in project order). The emit-stage copy list is
built by enumerating `instance_indices` in order
(`project_slice/gcode_emit/layers/instances.rs:44-63`); later passes
only annotate `position`/`arrange_order` fields and never reorder the
per-object vector (`instances.rs:93,124`). Copy 0 is thus the same
instance upstream numbers `instances()[0]`: neither sorted by placed
position nor by print order. The belt-brim arm of the same function
already relies on this (`Print.cpp:3224` first-instance shift;
`first_layer.rs:72-84`).

## Included behaviour

- In `export_object_footprint`, merge first-slice polygons for
  `copies.len()` copies when the defined-box gate holds (the existing
  `has_brim` computation: flat plate plus `supported_brim`), otherwise
  for `copies[0]` only (`Print.cpp:3205-3218`).
- The support-spacing merge stays gated per copy
  (`Brim.cpp:973-979`); the belt-brim arm, area, and layer height are
  unchanged. Single-copy objects are unaffected.

## Deferred behaviour

- Wipe-tower `bbox_objects` entry and its `bbox_all` merge
  (`OrcaSlicer.cpp:8026-8042`), and the multi-filament
  `filament_ids`/`filament_colors` lists (`OrcaSlicer.cpp:8045-8049`).
- The painted arm of `has_brim()` (`Print.hpp:421`): also widens
  G-code output, not only the plate bounds.
- Belt multi-copy refusal in the belt-brim arm (pre-existing).

## Witnesses

Measured at this slice's base in both lanes, Native first, on a
Native-resaved two-instance bridge project (second instance seeded by
duplicating the build item and instance record, then Native-resaved);
G-code equal modulo the generated-by line in every cell:

- Two copies, `brim_type=no_brim`: Native `bbox_all` and
  `bbox_objects[0].bbox` are `[113.0, 123.0, 143.0, 133.0]` (first copy
  only); Ares writes `[113.0, 123.0, 191.0, 133.0]` (both copies).
- Two copies, `brim_type=auto_brim` control: both write
  `[113.0, 118.779821, 191.0, 137.322586]`.
- One copy, `brim_type=no_brim` control: both write
  `[113.0, 123.0, 143.0, 133.0]`.
