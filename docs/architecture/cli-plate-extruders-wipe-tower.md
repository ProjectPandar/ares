# CLI plate extruder count for wipe towers

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).

## Upstream behaviour

- `PartPlate::get_extruders_under_cli(true, config)` (`PartPlate.cpp:3247-3430`, specifically
  `:3284-3296`) walks the plate's `obj_to_instance_set`, skips instances marked `printable == false`,
  and includes every object that has at least one printable instance on the plate even when that
  instance lies partly outside the plate bounds.
- `OrcaSlicer.cpp:5715-5812` and saved-plate tower sizing use this count to decide whether a plate
  needs a wipe tower and to size `wipe_tower_x` / `wipe_tower_y`.

## Port

| Upstream | Ares |
| --- | --- |
| `PartPlate::get_extruders_under_cli` | `plater::plate_list::extruders::PlateList::cli_plate_extruders` |
| CLI global tower filament counts | `plater::arrange_job::wipe_tower::PlaterSession::cli_plate_filament_counts` |
| Saved plate tower eligibility | `plater::arrange_job::cli::saved_plate` |

## Scope

- Included: counting printable instances on the plate regardless of bed containment, skipping
  non-printable instances, and reusing the shared object-extruder collection.
- Deferred: GUI-only `get_extruders` paths keep `contains_any_totally` via `plate_extruders`.
