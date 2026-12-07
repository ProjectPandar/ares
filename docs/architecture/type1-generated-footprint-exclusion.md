# Type1 generated rib tower bed exclusion

Port the generated-footprint exclusion check from OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) for Type1 rib towers with a legacy 2D `bed_exclude_area`.

## Generated footprint

`Print::_make_wipe_tower` uses the generated mesh bottom, including the brim and rib offset, and places it in plate-local coordinates. After checking printable-area containment, it intersects that same footprint with `get_bed_excluded_area(m_config)`. A nonempty intersection throws `Slic3r::SlicingError`. The exclusion check also runs when there are no shared printable polygons to check. See `src/libslic3r/Print.cpp:5488–5489,5628–5644,7234–7243` and [Type1 generated rib tower printable clearance](type1-generated-footprint-clearance.md).

Extend `Data::validate_printable_bottom` in `crates/ares-core/src/project_slice/gcode_emit/wipe_tower/geometry/bottom.rs`, called from `layers/schedule.rs` after tower generation. Intersect the already placed footprint with the configured `bed_exclude_area` in the same plate-local coordinate frame. Use the polygon intersection result for both explicit and automatic brims. Keep the printable-area rejection first when both checks would reject.

Defer the estimate-time exclusion check (`Print.cpp:1717–1719`), per-nozzle and 3D exclusion regions, non-rib walls, and Type2 towers.

## Rejection contract

Return `SliceError::Slicing` with the applied plate metadata and `Prime tower is too close to an exclusion area, and collisions will be caused.\n`. The existing CLI mapping appends the final newline to stderr, exits `156` on Linux, and writes `return_code: -100` and `error_string: "Failed slicing the model. Please verify the slicing of all plates on Orca Slicer before uploading."` in `result.json`. The rejected plate produces no G-code. See `crates/ares-cli/src/failure/mapping.rs` and [Type1 generated rib tower printable clearance](type1-generated-footprint-clearance.md).

## Witnesses and controls

Derive the cases from `tests/parity/bbl-type1-tower/support-short.3mf` by editing only `Metadata/project_settings.config`. Set `wipe_tower_y` to `["218"]`, retaining X15 and `prime_tower_skip_points="0"`. Retain the change script with its explicit X and Y moves. Encode each `bed_exclude_area` as the four corners of the indicated rectangle in bed coordinates. Use `prime_tower_brim_width="-1"` for auto brim.

| Case | Exclusion rectangle (mm) | Fillet | Brim | Expected in both Native lanes |
| --- | --- | --- | --- | --- |
| Explicit brim, front rib | `[10,11.5] × [216,229]` | Off | 3 mm | Generated exclusion rejection |
| Explicit brim, rear rib | `[10,11.5] × [241,252]` | Off | 3 mm | Generated exclusion rejection |
| Auto brim, front edge | `[17,35] × [216.5,217.5]` | Off | Auto | Generated exclusion rejection |
| Auto brim, rear rib | `[14,14.5] × [241,250]` | Off | Auto | Generated exclusion rejection |
| Exclusion moved west | `[6,7.5] × [216,229]` | Off | 3 mm | Exit `0` and whole-stream parity |
| Brim disabled | `[10,11.5] × [216,229]` | Off | 0 mm | Exit `0` and whole-stream parity |
| Fillet enabled | `[10,11.5] × [216,229]` | On | 3 mm | Exit `0` and whole-stream parity |

In the official and seeded lanes, run Native first and compare stderr, exit, `result.json`, and absence of G-code for all four rejections. Compare the full G-code stream for the three controls using the existing generator-line normalizer. Run the existing generated-footprint printable-area cases as regressions.
