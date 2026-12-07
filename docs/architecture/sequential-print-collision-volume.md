# Shared bed collision volumes in sequential printing

Port the shared collision-volume check in OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) for a sequential print with multiple instances and one physical extruder.

## Upstream behavior

`Print::validate` invokes `Print::sequential_print_clearance_valid` for a `by object` plate with multiple instances (`src/libslic3r/Print.cpp:2238–2254`). The validator translates bed exclusion regions by the plate origin and checks each instance for exclusions before comparing it against the other inflated hulls (`src/libslic3r/Print.cpp:895–900,143–150,933–975`).

`colliding_bed_exclusion` checks the legacy exclusion area first, then collision volumes for the resolved extruder (`src/libslic3r/Print.cpp:170–215`). An intersecting volume contributes the object-name diagnostic with the one-based extruder number (`src/libslic3r/Print.cpp:951–971`).

`ModelInstance::intersects_bed_exclude_region` tests each model-part mesh with the composed instance and volume transform against the region's XY polygon and Z interval. It detects both triangle intersections and a collision prism enclosed by the solid. See `src/libslic3r/Model.cpp:3753–3836`.

## Rust boundary

Extend `sequential_clearance::validate` in `crates/ares-core/src/print/validate/sequential_clearance.rs`. Resolve shared collision volumes from the applied printer configuration with the existing bed-exclusion resolver in `crates/ares-core/src/options/bed_exclusion.rs`. Translate the regions by the plate origin and call `model_part_intersects_region` in `crates/ares-core/src/options/bed_exclusion/intersection.rs:336` with each model part's mesh and composed transform. Use that helper for the entire mesh intersection, including containment. Give the existing legacy area diagnostic precedence for the same instance and collect the volume diagnostic at the existing bed-exclusion step before the horizontal clearance diagnostic.

This slice covers shared-volume admission through the existing sequential validator. Per-extruder volume selection, automatic extruder assignment, and the layer-mode validation path are separate upstream boundaries.

## CLI contract

`Print::validate` tags the rejection `STRING_EXCEPT_OBJECT_COLLISION_IN_SEQ_PRINT`. The CLI prints the diagnostic to stderr, maps the tag to `CLI_OBJECT_COLLISION_IN_SEQ_PRINT`, records the failure, and exits. See `src/libslic3r/Print.cpp:2250–2253`, `src/OrcaSlicer.cpp:7009–7017,7026–7040`, and `src/libslic3r/Utils.hpp:84`.

Return `SliceError::SequentialPrintCollision` with the existing applied plate metadata. The mapping in `crates/ares-cli/src/failure/mapping.rs:219–243` supplies Linux exit `193` and `result.json` with `return_code: -63`. Its `error_string` is `Object conflicts were detected when using print-by-object mode. Please verify the slicing of all plates in Orca Slicer before uploading.` See `src/OrcaSlicer.cpp:233` for the corresponding upstream string. The rejection precedes G-code emission.

## Witness and controls

Commit two 3MF projects under `tests/parity/validation/sequential-clearance/` and load them directly in the CLI parity tests. Derive them from `tests/parity/validation/kobra3-centered/0.4-outer-only-two-objects.3mf`. Place the two cubes at XY `(127.5, 127.5)` and `(20, 20)`. Keep the stock clearance radius and set `print_sequence` to `by object` and `bed_exclude_volume_mode` to `shared`. Both projects have the volume footprint `131x125,135x125,135x130,131x130` in bed coordinates. Change only the Z interval between the two projects.

| Fixture | Z interval (mm) | Expected in both lanes |
| --- | --- | --- |
| `shared-volume-intersection.3mf` | `4..6` | Exit `193`, matching `result.json`, stderr `cube10.stl intersects a collision volume for extruder 1.` followed by a newline, and an empty G-code output set |
| `shared-volume-above.3mf` | `11..13` | Exit `0` and byte-identical whole G-code after the existing generator-line normalization |

Run Native first under both the Official and Seeded CI profiles. The witness must reproduce the exit mismatch against the baseline. Compare the rejection result with the existing `result.json` normalizer and compare stderr byte for byte. Run the five existing `cli_sequential_clearance` tests alongside the new cases, including the Native reference check and the horizontal, rod, lid, and last-object clearance cases.
