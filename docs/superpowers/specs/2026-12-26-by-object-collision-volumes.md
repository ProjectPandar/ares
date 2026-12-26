# By-Object Multi-Extruder and Per-Extruder Collision Volumes

## Upstream Source Boundary
- `OrcaSlicer/src/libslic3r/Print.cpp:170-216`: `colliding_bed_exclusion(const Print&, const PrintObject&, const ModelInstance&, const std::vector<std::vector<BedExcludeRegion>>&)`
- `OrcaSlicer/src/libslic3r/Print.cpp:951-971`: `Print::sequential_print_clearance_valid` collision-volume and exclusion-area checks per printable instance

## Ares Destination Boundary
- `crates/ares-core/src/print/validate/layered_exclusion.rs`: share the `colliding_bed_exclusion` resolver (`Exclusion::prepare` and per-instance collision classification) across layered and sequential validation.
- `crates/ares-core/src/print/validate/sequential_clearance.rs`: replace the single-extruder `Shared`-only `shared_collision_volumes` helper with the upstream `colliding_bed_exclusion` path for all `BedExcludeVolumeMode` modes (`Shared`, `ToolheadOffset`, `PerExtruder`) and multi-extruder printers.

## Included Upstream Behavior
- Resolve `get_bed_excluded_regions_by_extruder` shifted by `project.plate_origin()`.
- Legacy `bed_exclude_area` regions (`!is_collision_volume()`) are checked first and report `"<name> is too close to exclusion area. There may be collisions when printing."`.
- For collision volumes (`is_collision_volume()`):
  - When `is_auto_filament_map_mode(filament_map_mode) && is_bbl`, block only when every extruder's collision-volume group intersects the instance, reporting `"<name> intersects collision volumes for every available extruder."`.
  - Otherwise expand mixed filaments to their component filaments, map each used filament to its resolved extruder via `bed_exclusion_extruder_for_filament`, and report the first intersecting extruder as `"<name> intersects a collision volume for extruder <N>."`.
- Preserve `single_object_exception` aggregation (joining multiple instance errors with `"\n"` and clearing `link` when more than one error is recorded) and `CLI_OBJECT_COLLISION_IN_SEQ_PRINT` (`-63`).

## Deferred Adjacent Behavior
- GUI selection jump targets (`ModelInstance*`) beyond existing `WarningLink::object` metadata.
