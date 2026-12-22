# Spiral vase mode material and region validation

## Rewrite boundary

Authority: OrcaSlicer v2.5.0 (`40ecc66f7`).

| Upstream | Behavior | Rust destination |
| --- | --- | --- |
| `Print.cpp:2323-2330` | spiral mode: count applied print-object instances; reject copies > 1 unless `print_sequence == ByObject` with `"Please select \"By object\" print sequence to print multiple objects in spiral vase mode."` | `print/validate.rs::validate_spiral_copies` (already present) |
| `Print.cpp:2331-2338` | for every print object and every `object_extruders()` entry `ext`, if `ext < filament_is_mixed.size() && filament_is_mixed[ext]`, reject with `"Spiral (vase) mode does not work when an object contains more than one material."`, key `"spiral_mode"` | `validate_spiral_copies` using `project_slice::extruders::collect_project_object_extruders` and raw `filament_is_mixed` |
| `Print.cpp:2339-2347` | first print object's `all_regions()`: if > 1 and any region other than the first is not `Layer::is_perimeter_compatible`, reject with the same message | `validate_spiral_copies` using `ResolvedProjectObject::all_regions` and the existing `Layer.cpp::is_perimeter_compatible` port |
| `Layer.cpp:157-215` | `is_perimeter_compatible` compares filament ids, wall loops/sequence, is_infill_first, per-extruder speeds (`inner_wall`, `outer_wall`, `small_perimeter`, `small_support_perimeter`, `gap_infill`), gap-fill filter, overhang wall/detect/unsupported-last, reverse flags/threshold, wall direction, serialized inner/outer line widths, thin wall, overlaps, single-wall flags, top-surface min width, and seam/scarf fields | `project_slice/perimeters/groups/compatibility.rs` (add missing `small_support_perimeter_speed` and `unsupported_wall_last`) |

The early return on `ByObject` is removed: upstream only skips the copy-count
check, not the material and region checks.

## Included

- Spiral-mode mixed-filament rejection across all applied objects' object extruders.
- Spiral-mode single-object multi-region compatibility rejection using the full
  `is_perimeter_compatible` field list.
- Belt admission keeps calling the same shared validation function, passing the
  project raw settings.

## Deferred

None in `Print.cpp:2323-2347` or `Layer.cpp:157-215`. Per-part gradient region
tagging remains in `perimeters/groups.rs` (upstream `Layer.cpp:242`) and is
unchanged.

## Witness

Public Native-backed validation test: a two-filament project with
`filament_is_mixed` set on a used filament and `spiral_mode=1` must match Native's
`Print::validate` rejection (exit 205, exact message, no G-code). A single-object
multi-region project with an incompatible modifier region must also match Native.
