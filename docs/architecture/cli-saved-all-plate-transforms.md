# Apply saved project transforms before slicing all plates

Accept `--orient 0`, `--orient 1`, `--scale FACTOR` and `--rotate DEGREES`
with `ares --slice 0 --outputdir DIR PROJECT.3mf` for one saved Orca/BBL
project using retained presets. Apply the ordered volume transforms once
to the whole admitted project, then run requested orientation once per
object before the existing batch precheck and slicing.

## OrcaSlicer order

The reference is OrcaSlicer v2.5.0 at `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.
Paths are relative to its `src/` directory.

1. `OrcaSlicer.cpp:1573–1576,1758` sends the slice ID to the 3MF loader.
   The loader filters the object population by saved membership for a
   valid positive ID. ID `0` admits the whole saved project.
   `libslic3r/Format/bbs_3mf.cpp:2202–2222`.
2. The transform loop visits the supplied keys in first-occurrence order
   and reads the final scalar for each key. Z rotation updates and
   recenters the volumes as the loop visits `rotate`. Scale narrows the
   factor to `float` and scales the volumes as the loop visits `scale`.
   Both operations visit the model objects admitted at import.
   `libslic3r/Config.cpp:1865–1872,1910–1917`, `OrcaSlicer.cpp:8203–8227,4909–5152`,
   `libslic3r/Model.cpp:1950–1964`.
3. `orient` records eligibility in the loop. `0` disables orientation and
   `1` enables it. The pass after the loop scores the transformed geometry,
   rotates each marked object and puts it on the bed. Moving `--orient 1`
   within argv leaves that phase order intact.
   `OrcaSlicer.cpp:4973–5003,5267–5288`, `libslic3r/Orient.cpp:625–636`.
4. The slice action enables the batch precheck for `0` and visits all plates
   in order. For positive `N`, it visits only plate `N`, using the objects
   admitted by the import and the applicable model actions.
   `OrcaSlicer.cpp:6443–6528`.

## Rust destination

Extend the saved-route admission in `args/saved_transform.rs` to include
`--slice 0` for the transforms above. Reuse the existing saved argument
parser and volume action order. Carry the requested orientation and ordered
volume actions from the zero-plate branch in `direct_project.rs` through
`slice_plates.rs` into `ares-core`'s `project_slice/cli_plates.rs`. Preserve
explicit orientation until admission can check Orca/BBL provenance.

Reuse `Project::apply_cli_saved_transforms` in `project/domain/cli_transform.rs`
with the all-import scope for `0` and the selected import scope for positive
`N`. Use the sequencing in `project_slice/state.rs` to apply the volume actions,
then `apply_cli_orientation` for explicit `1`. Both stages operate on the same
live objects. Project each `plate_view` from that model and keep the existing
batch precheck, plate numbering, report and G-code publication.

Deferred for the zero-plate route are X/Y rotation, transforms with preset
replacement or refresh, export combinations and new arrangement behavior.
The existing selected-plate transform specifications continue to define
positive selection. [Selected-plate order](cli-saved-project-transform-order.md)
[Selected-plate orientation](cli-saved-project-orient.md)

## Public verification

Replace only the shared mesh in `tests/parity/custom-gcode-overview/two-plates.3mf`
with an asymmetric tetrahedron, preserving both saved plate records, instance
membership, poses and embedded presets. Pair Native and Ares on the same bytes
and `--slice 0 --outputdir out` in both the official and seeded lanes.

| Added options | Native layers / max Z on each plate |
| --- | ---: |
| Omitted | 81 / 16.2 mm |
| `--orient 0` | 81 / 16.2 mm |
| `--orient 1` | 30 / 6 mm |
| `--scale 1.5` | 102 / 20.4 mm |
| `--rotate 90` | 81 / 16.2 mm, with different extrusion XY from omission |
| `--orient 1 --scale 1.5` | 45 / 9 mm |
| `--scale 1.5 --orient 1` | 45 / 9 mm |
| `--orient 1 --rotate 90` | 57 / 11.4 mm |
| `--rotate 90 --orient 1` | 57 / 11.4 mm |

Require process and report success, `plate_index: 0`, two ordered plate
records, the `plate_1.gcode` and `plate_2.gcode` inventory, and complete ordered
G-code parity for each plate. Use the existing generator and report
normalization. Explicit `--orient 0` matches omission on both plates. Before
this change, omission passes and each explicit case exits `2` at Ares
argument admission with an empty output directory.

Run the following six existing controls in both CI parity profiles.

- `cli_slice_all_plates_exports_every_plate_in_order`
- `cli_slice_all_plates_preflights_later_plates_before_export`
- `force_orient_changes_the_selected_saved_plate`
- `disable_orient_preserves_the_selected_saved_plate`
- `scale_then_rotate_recenters_the_scaled_volumes`
- `rotate_then_scale_retains_the_unscaled_recenter_offset`
