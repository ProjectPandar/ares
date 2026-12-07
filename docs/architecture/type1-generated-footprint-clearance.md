# Type1 generated rib tower printable clearance

Port the post-generation printable-area check for Type1 rib towers from OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).

## Generated footprint

`src/libslic3r/Print.cpp:5488–5489` passes the generated tower dimensions, real brim width, rib dimensions, and wall fillet setting to `WipeTowerData::construct_mesh`. Its rib branch (`:7234–7243`) builds the bottom with `WipeTower::rib_section` (`GCode/WipeTower.cpp:1881–1920`), including rounding when fillets are enabled. It uses the first polygon from the brim offset when that offset returns a polygon and retains the rib section otherwise. It then translates the bottom by the scaled generated rib offset.

`Print::_make_wipe_tower` (`Print.cpp:5628–5640`) rotates that bottom about the local origin and translates it by the selected plate's tower position after the placement clamp. It differences the full polygon against the shared printable polygons in plate-local coordinates. The bounding boxes in the diagnostic describe the input polygons. A nonempty difference triggers rejection when the shared printable polygon list is nonempty. `get_extruder_shared_printable_polygon` (`:5027–5040`) uses the bed outline when fewer than two nozzles are configured, the list of per-extruder areas is empty, or any per-extruder area has fewer than three vertices. Otherwise it intersects all configured per-extruder areas.

Ares already carries the generated dimensions, real brim width and rib offset in `crates/ares-core/src/project_slice/gcode_emit/wipe_tower/type1/data.rs`. Use those values to build the containment polygon after tower generation and before G-code emission. `wipe_tower/geometry/bottom.rs` provides rib-section and brim-offset geometry. Its current chamber consumer receives the bottom before the rib-offset translation, so apply that translation at the containment boundary before rotation. Use the applied, clamped position for the selected plate and the same polygon intersection and difference operations as the estimate check. This slice covers the printable-area branch for the Type1 rib bottom.

## Rejection contract

Both checks write `Prime tower is partially outside the printable area, and it cannot be printed.` followed by two newlines to stderr. The estimate check runs during applied-project validation. The generated-footprint check runs during slicing. See [estimated prime-tower printable clearance](estimated-prime-tower-printable-clearance.md).

| Check | Geometry and stage | Error path | Linux exit |
| --- | --- | --- | --- |
| Pre-generation estimate | Estimated body and explicit brim in `Print.cpp:1659–1695,1728–1737` | Ares `crates/ares-core/src/print/validate/estimated_tower.rs` returns `SliceError::LayeredPrintCollision`, mapped to `-64` and the object-conflict result message | `192` |
| Post-generation footprint | Generated rib bottom with its real brim in `Print.cpp:5628–5640` | Native throws `Slic3r::SlicingError`. `src/OrcaSlicer.cpp:7280–7285` writes the diagnostic to stderr and records `-100` with the generic slicing failure result message | `156` |

Return Ares `SliceError::Slicing` from the generated-footprint check with the Native message and the slice's applied plate metadata. The existing CLI mapping in `crates/ares-cli/src/failure/mapping.rs` appends a newline to the error text, which already ends in a newline in Native's exception. The CLI also owns result serialization and exit status. The Linux `result.json` must report `return_code: -100` and `error_string: "Failed slicing the model. Please verify the slicing of all plates on Orca Slicer before uploading."`. No G-code file is produced for the rejected plate.

## Witness and controls

Use `tests/parity/bbl-type1-tower/support-short.3mf` (SHA256 `41e99a69ada93e5f0e4ce7aaf494536c4f1ce593c0c3ceb8c650627529f8475e`). Edit only `Metadata/project_settings.config` in the derived projects. The source uses a 3 mm explicit tower brim and `prime_tower_skip_points=0`.

| Project | Modification | Expected in both Official and Seeded lanes |
| --- | --- | --- |
| Square rib corners | Set `wipe_tower_fillet_wall` to `"0"` | Native reports a generated footprint reaching Y256.42 on the Y256 bed. At `d3647375cf`, Ares exits `0` and exports 19,336 lines. Require the Native `156` / `-100` failure, stderr match and absence of G-code. |
| Rounded corners | Original project | Exit `0` and full 20,153-line parity |
| Y inset | Square corners with `wipe_tower_y` changed from `["220"]` to `["218"]` | Exit `0` and full 19,336-line parity |
| Brim off | Square corners at the saved position with `prime_tower_brim_width` set to `"0"` | Exit `0` and full 18,942-line parity |

Run Native first in each lane and compare to the corresponding Ares run. Use the existing generator-line normalizer for whole-stream controls. The original rounded-corner input with only `wipe_tower_rotation_angle="27"` exercises the earlier estimate failure and retains its `192` / `-64` result with the same stderr diagnostic.
