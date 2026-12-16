# Saved sliced export EFC-outline plate bounding boxes

## Boundary

Upstream writes `Metadata/plate_1.json` per plate from the plate bounding data
built in `OrcaSlicer.cpp:8015-8025`: `PrintObject::get_first_layer_bbox`
(`Print.cpp:3197-3221`) supplies each object's `bbox`, `area`, `layer_height`,
and `name`. `PlateBBoxData::to_json` (`GCode/ThumbnailData.cpp:28-44`)
serializes the record and `_add_bbox_file_to_archive`
(`Format/bbs_3mf.cpp:7045-7060`) writes it.

`get_first_layer_bbox` starts with the first layer's raw `lslices_bboxes`
translated by `instances()[0].shift_without_plate_offset()`
(`Print.cpp:3205-3211`) and sums `area` from the raw `layer->lslices`
(`Print.cpp:3212-3214`). When `has_brim()` holds and
`firstLayerObjectBrimBoundingBox.defined` is set, it replaces `bbox` with that
defined box (`Print.cpp:3220-3221`); `area` stays the raw-layer sum.

The defined box is built in `make_brim` (`Brim.cpp:963-984`) for each print
object. Its base polygons are `brim_slices`: when
`use_brim_efc_outline(*object)` holds they are
`get_print_object_bottom_layer_expolygons(*object)`, otherwise the raw
`object->layers().front()->lslices` (`Brim.cpp:965-966`). The gate is
`brim_use_efc_outline && elefant_foot_compensation > 0 &&
elefant_foot_compensation_layers > 0 && raft_layers == 0`
(`Brim.cpp:96-102`). `get_print_object_bottom_layer_expolygons` closes each
first-layer region's post-compensation `slices.surfaces` with
`float(SCALED_EPSILON)` (`Brim.cpp:152-158`). The defined box then merges, for
every instance translated by `shift_without_plate_offset()`: the
`brim_slices` contour extents (`Brim.cpp:967-972`), the front support layer's
`support_fills.polygons_covered_by_spacing()` coverage (`Brim.cpp:973-979`),
and every `brimAreaMap` entry belonging to the object
(`Brim.cpp:980-983`).

Ares already carries the defined-box composition in `export_object_footprint`
(`crates/ares-core/src/project_slice/gcode_emit/footprint/first_layer.rs:27-103`).
For a flat-plate object where `has_brim` holds, it merges the instance-shifted
base outline points for all copies (`first_layer.rs:64-69`), the front support
layer spacing coverage per copy (`first_layer.rs:70-75`), and the object's
generated brim area bounds through `BrimPlan::covered_bounds`
(`first_layer.rs:89-93`). The belt-brim apron areas remain a separate merge
(`first_layer.rs:76-88`). Outside the `has_brim` gate only the first copy's
base outline is merged (`first_layer.rs:64`). `archive.rs:34-56` stores
`ObjectFootprint.bounds` in `SlicedArchiveObject.bounds`, and
`project/export/xml/plate.rs:36-37` writes it to `bbox_objects[].bbox`
while `:53-66` merges `bbox_all`.

The missing part is the `brim_slices` source. `export_object_footprint` takes
`first_slice` from the raw `lslices` (`first_layer.rs:45`) because
`compensation.rs:215-270` restores `lslices` from pre-EFC backups
(`:226-228`) while the post-EFC region surfaces live in `raw_slices`
(`:249-265`). The existing shared helpers implement the upstream gate and
outline: `project_slice/gcode_emit/brim/outline.rs:13-18` (`efc_enabled`) and
`:25-38` (`bottom_regions`, closing `raw_slices(region, 0)` with
`SCALED_EPSILON`), already used by `brim.rs:142-144`. The footprint path never
invokes them, so under `brim_use_efc_outline` with positive EFC it writes the
raw first-layer box where upstream writes the closed post-EFC bottom-region
box.

## Included behaviour

- When the flat-plate `has_brim` gate and the existing
  `outline::efc_enabled` gate both hold, `export_object_footprint` takes its
  base contour source from the existing `outline::bottom_regions` helper over
  all copies instead of raw `first_slice`, while keeping the support-spacing,
  brim-covered-bounds, belt-brim, plate-origin, and instance-count merges
  above. The helper's `Result` propagates through `export_object_footprint` to
  `archive.rs`.
- `area`, `layer_height`, and every other archive member stay unchanged:
  `area` remains summed from raw `first_slice` (`Print.cpp:3212-3214`,
  `first_layer.rs:96-98`), and the default first-copy / brimmed-all-copies
  slice count is preserved.
- Without `has_brim` or without `outline::efc_enabled`, the base contour
  source remains the raw first slice; the existing gate controls (`flag=0`,
  `EFC=0`, and the other brim types) keep their current output.

## Deferred behaviour

- `first_layer_object_center` and other G-code consumers are unchanged; the
  measured motion is identical once the archive is compared, so no second
  path is added here.
- Painted-ear disc geometry, offsets, and snapping (`brims/ears.rs`) are
  unchanged.
- The wipe-tower `bbox_objects` entry and its `bbox_all` merge
  (`OrcaSlicer.cpp:8027-8043`) remain out of scope.

## Witnesses

Measured at this slice's base in both lanes, Native first, on Native-resaved
inputs sliced with `--slice 1 --export-3mf`:

- `tests/parity/validation/brim_support_and_painted_ears/painted-efc.3mf`
  (`brim_use_efc_outline=1`, `elefant_foot_compensation=0.1`, one layer, no
  raft, painted brim width 5, support enabled): Native and Ares both write
  `area=84.0`; Native `bbox_all`/`bbox_objects[0].bbox` is
  `[105.0,105.1,115.0,117.1]`, Ares before the fix is
  `[105.0,105.0,115.0,117.1]`. Only `Metadata/plate_1.json` differs in the
  archive; the flag-off control `painted-efc-control.3mf` matches
  `[105.0,105.0,115.0,115.0]` in both engines.
- `tests/parity/brim-consumes-efc-region-polygons/inner-efc0p3-outline1.3mf`
  (gate open, `elefant_foot_compensation=0.3`, inner-only width 2): Native
  `[95.3,95.3,124.7,124.7]` with `area=740.0`, Ares before the fix
  `[95.0,95.0,125.0,125.0]`; only `Metadata/plate_1.json` differs. The
  `elefant_foot_compensation=0` control `inner-efc0-outline1.3mf` matches
  `[95.0,95.0,125.0,125.0]` in both engines.
- Other brim types with the gate open and positive EFC
  (`outer-efc0p3-outline1.3mf`, `both-efc0p3-outline1.3mf`,
  `ears-efc0p3-outline1.3mf`, `auto-efc0p3-outline1.3mf`) keep matching their
  Native archives in both lanes.
