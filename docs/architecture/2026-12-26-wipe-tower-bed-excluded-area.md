# Prime Tower Footprint Check Against Bed-Level Exclusion Areas

## Upstream Source Boundary
- `OrcaSlicer/src/libslic3r/Print.cpp:5627-5645` (`Print::_make_wipe_tower` generated footprint validation)
- `OrcaSlicer/src/libslic3r/PrintConfig.cpp:14347-14363` (`get_bed_excluded_area`)
- `OrcaSlicer/src/libslic3r/GCode/TimelapsePosPicker.cpp:104` (bed-level exclusion polygons)

## Rust Destination Boundary
- `crates/ares-core/src/options/bed_exclusion/api.rs` (`get_bed_excluded_area_at`)
- `crates/ares-core/src/options/bed_exclusion.rs` (re-export)
- `crates/ares-core/src/project_slice/gcode_emit/wipe_tower/geometry/bottom.rs` (`Data::validate_printable_bottom`)
- `crates/ares-core/src/project_slice/gcode_emit/timelapse_pos/scene.rs` (reuse `get_bed_excluded_area_at`)

## Included Behavior
- Expose `get_bed_excluded_area_at(&DynamicPrintConfig, CoordinateScale)` matching `PrintConfig.cpp:14347-14363`: returns all flattened `get_bed_excluded_regions_at` polygons touching the bed (`(!region.has_z_range || region.z_min <= EPSILON) && region.z_max > EPSILON`), combining legacy `bed_exclude_area` with bed-touching shared/per-extruder/toolhead-offset 3D collision volumes.
- Update `wipe_tower::Data::validate_printable_bottom` (`Print.cpp:5643-5644`) to test the generated prime tower footprint against `get_bed_excluded_area_at` instead of only legacy `bed_exclude_area`, raising `"Prime tower is too close to an exclusion area, and collisions will be caused.\n"` when intersecting.
- Deduplicate `timelapse_pos/scene.rs` to call `get_bed_excluded_area_at`.

## Deferred Behavior
- Pre-generation `print/validate/estimated_tower.rs` continues to use `full_height_bed_exclusion_polygons` (`Print.cpp:218-225,1596`), which already matches upstream.
