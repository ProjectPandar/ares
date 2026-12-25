# Plate-Local Brim Geometry and Final Plate-Origin Shift (`Brim.cpp:69-85,669-705,905-912,990-1000`)

## Upstream Boundary

- `OrcaSlicer/src/libslic3r/Print.cpp:7135-7140` (`PrintInstance::shift_without_plate_offset`): subtracts `Point(scaled(plate_offset.x()), scaled(plate_offset.y()))` from `instance.shift`.
- `OrcaSlicer/src/libslic3r/Brim.cpp:69-93` (`append_and_translate`): translates every object brim area, no-brim mask, hole mask, and object island by `instance.shift_without_plate_offset()`, so all plate-level brim clipping, bed-border subtraction (`Brim.cpp:669-705`), wipe-tower exclusions (`Brim.cpp:676-683`), bed exclusion volumes (`Brim.cpp:711-713`), contact retention (`Brim.cpp:725-751`), uncombined claiming (`Brim.cpp:952-958`), and brim infill generation (`Brim.cpp:819-903`) run in plate-local coordinates (near the positive bed origin instead of large or negative multi-plate coordinates).
- `OrcaSlicer/src/libslic3r/Brim.cpp:905-912` (`makeBrimInfillImpl`): translates the generated brim infill polylines by `scaled_plate_offset` at the end when `apply_plate_offset` is true.
- `OrcaSlicer/src/libslic3r/Brim.cpp:989-1000` (`make_brim`): translates `islands_area` and `objectBrimAreasByInstanceOut` by `plate_shift` after infill generation.

## Rust Destination Boundary

- `crates/ares-core/src/project_slice/gcode_emit/brim/owner.rs`:
  - `instance_shifts()` subtracts `plate_shift` from `footprint::instance_shift(...)` so `append_mask`, `append`, `clip_plate`, `retain_contacts`, uncombined claiming, and `crate::brims::ears::paths::from_area` all operate in plate-local coordinates.
  - `finalize_areas()` translates the final infill `paths`, per-instance `area` (`InstanceArea`, `BrimPlan.area`, `covered_hull`), and `owner_area_bounds` by `+plate_shift` after infill generation (`Brim.cpp:905-912,989-1000`).
- `crates/ares-core/src/project_slice/gcode_emit/brim/bed_area.rs`:
  - `clip_plate()` builds bed and `extruder_printable_area` polygons directly in plate-local coordinates (matching `Model::getBedPolygon()` / `extruder_unprintable_area` and the already plate-local `tower_exclusions` and `clip_collision_volumes`).

## Included vs Deferred

- Included: plate-local coordinates for all flat-plate brim generation, clipping, retention, uncombined claiming, and infill, with final `+plate_shift` applied to output loops, areas, and bounds.
- Deferred: combined-brim infill (`Print.cpp:4366-4382`, `makeBrimInfillFromPlateCoordinates`) continues to operate on the translated `instance_areas` exactly as upstream does.
