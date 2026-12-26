# AutoLift plate-local instance shifts on multi-plate prints

When `z_hop_types` includes `Auto`, OrcaSlicer detects whether a travel segment crosses a recent
overhang in the **plate-local** coordinate frame. On Plate 1 (`plate_origin == (0, 0)`), world and
plate-local instance shifts coincide. On Plate 2 and later (`plate_origin != (0, 0)`), comparing a
plate-local travel segment against world-space overhang instance shifts misses every overhang and
falls back to Slope Lift instead of Spiral Lift.

## Source boundary

OrcaSlicer v2.5.0 (`40ecc66f7`). Paths are relative to `src/libslic3r/`.

- `Print.cpp:875-893` (`Print::layers_sorted_for_object`): populates `objects_instances_shift` with
  `object->get_instances_shift_without_plate_offset()`.
- `PrintObject.cpp:4650-4658` (`PrintObject::get_instances_shift_without_plate_offset`): returns
  `instance.shift_without_plate_offset()` for each instance.
- `Print.cpp:7135-7140` (`PrintInstance::shift_without_plate_offset`): subtracts
  `Point(scaled(plate_offset.x()), scaled(plate_offset.y()))` from `instance.shift`.
- `GCode.cpp:10790` (`GCode::travel_to`): translates the clipped travel segment by
  `m_origin - m_writer.get_xy_offset()` into the same plate-local frame before checking each
  object's overhang polygons translated by `+objects_instances_shift`.

## Ares destination boundary

- `crates/ares-core/src/project_slice/gcode_emit/motion/auto_lift.rs`: `Object::prepare` builds
  `shifts` via `footprint::instance_shift(...)` (world coordinates) without subtracting the scaled
  `traversal.project.plate_origin()`. `AutoLift::crosses_overhang` already translates the travel
  segment into the plate-local frame (`m_origin - xy_offset`), so subtracting the scaled plate
  origin from each shift aligns the overhang query frame with `Print.cpp:890,7135-7140`.

## Included and deferred behavior

- **Included**: Subtracting scaled `traversal.project.plate_origin()` from each cached instance
  shift in `Object::prepare` so `AutoLift::crosses_overhang` evaluates overhangs in plate-local
  coordinates across all plates.
- **Deferred**: No changes to overhang detection (`auto_lift/detect.rs`) or travel clipping
  (`AutoLift::crosses_overhang`).

## Verification

- Dual-lane (`official` and `seeded`) CLI parity test slicing an overhang object on Plate 2
  (`plate_origin = (307.2, 0)`) with `z_hop_types = Auto`, verifying byte-identical `plate_2.gcode`
  and `result.json` (including Spiral Lift `G17`/`G3` moves over the overhang).
