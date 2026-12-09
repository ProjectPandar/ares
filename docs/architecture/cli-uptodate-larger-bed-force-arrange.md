# Force arrangement after refreshing a saved CLI plate

This spec follows OrcaSlicer v2.5.0 at `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

## Scope

Compose [retained larger-bed placement](cli-uptodate-larger-bed-selected-plate.md)
with explicit `--arrange 1` on the top-level saved 3MF CLI with positive
`--slice N`. The witness keeps the retained printer identity, grows a
zero-origin rectangular bed in XY, and prints only plate 2 of a saved
Orca/BBL project. Forced arrangement uses the refreshed configuration
and grid. With `--arrange 0`, the slice uses the position produced by
the retained bed translation.

## Upstream ordering

1. Orca computes the retained printer's dimensions (`OrcaSlicer.cpp:4350–4382`),
   classifies admissible XY growth (`:4426–4430`), and loads the saved
   plate list and calls `translate_models` (`:4699–4713`). This moves
   loaded instances by `new_origin − old_origin + center_delta` and
   stored tower slots by the plate-local center delta, then updates the
   plate grid (`:4633–4652,4680–4696`).
2. **After** this translation, the explicit arrange option updates
   `need_arrange` (`OrcaSlicer.cpp:5051–5066`). A positive selector
   uses the selected-plate arm (`:5814–5845`). Orca collects printable
   instances that lie on or intersect the current plate and prepares
   them in the current grid's plate coordinates. The existing
   `arrangement::arrange` call and writeback operate on those polygons
   (`OrcaSlicer.cpp:6011–6064` and `src/libslic3r/Arrange.cpp:1300–1337`).
3. The slice loop uses the original plate index, skips unselected
   plates, and sets `model.curr_plate_index` (`OrcaSlicer.cpp:6524–6532`).
   The output and anchor slots use that original index.

In the witness, plate 2's origin moves from X=264 to X=300 mm. The
bed-center delta is `(+15,+10)` mm, so its saved cube moves by
`(+51,+10)` mm in world space and from `(70,75)` to `(85,85)` in
plate-local space **before** packing. Forced arrangement then places
it at `(125,120)`. The disabled tower anchors retain their refreshed
plate-local values in both larger-bed cases.

## Rust destination

Reuse the selected saved plate packer, `arrange_cli_project_plate` in
`crates/ares-core/src/plater/arrange_job/cli.rs`, from the embedded-preset
force-arrangement port `1b6c83da19300265b5ff16df90d69c2d9ef9316a`.
The implementation depends on a combined base that includes this
packer and the retained larger-bed placement port.

In that port, `crates/ares-cli/src/direct_project.rs:265` records
`args.arrange.forced()` in the CLI context. `project_slice/streaming.rs:153–159`
attaches `force_arrange` only to `ProjectInput::SavedCliBytes` when no
retained refresh is requested and chooses `ProjectInput::Bytes` otherwise.
`project_slice/state.rs:132–140` only calls the packer for the former
variant. Consequently retained native refresh bypasses the force step.

Carry the explicit choice through the retained native saved-project
slice path to the same packer. Keep `ProjectPresetRefresh::load` and
`SavedCliBed::recenter` responsible for the retained merge and grid
translation. Invoke packing after that work and config admission, before
final plate selection and print preparation. Use the selected import
membership, updated origin, and original plate and anchor indices.

Run the existing embedded-preset force, omit, and `--arrange 0` cases
from `1b6c83da19` on the combined base alongside the retained placement
cases. Require the embedded force center `(135.5,136)` and the two
control centers `(66,66)` with the existing G-code comparisons.

## Observable checks

Start with `tests/parity/custom-gcode-overview/two-plates.3mf`. Keep the
plate-2 cube's Z at 5 mm and its saved world XY at `(334,75)` instead of
`(374,110)`. Preserve membership and geometry. Set explicit inactive
tower slots to X `[15,65]`, Y `[220,80]`. Use the same retained machine
identity, process and filament files in all three rows, with only the
flat machine `printable_area` differing between the larger and equal
beds. Use top-level `--uptodate --slice 2 --arrange 0|1 --outputdir out`
with `--uptodate-settings 'machine.json;process.json'` and
`--uptodate-filaments filament.json`.

Require process/report `0/0`, only `plate_2.gcode`, the expected bed
and a disabled tower. Compare the first inner-wall center, selected
anchor, and both full stored anchor vectors at emitted precision.

| Case | Bed (mm) | Local center | Selected anchor | X / Y anchor vectors |
| --- | --- | --- | --- | --- |
| Larger refresh, `--arrange 1` | 250 × 240 × 250 | `(125,120)` | `(80,90)` | `[30,80]` / `[230,90]` |
| Larger refresh, `--arrange 0` | 250 × 240 × 250 | `(85,85)` | `(80,90)` | `[30,80]` / `[230,90]` |
| Equal-size refresh, `--arrange 0` | 220 × 220 × 250 | `(70,75)` | `(65,80)` | `[15,65]` / `[220,80]` |

Before the change, the larger forced case still publishes the correct
plate and bed with refreshed anchors, but Ares reports `(85,85)`.
Validate the failing-first case and both passing controls in official
and seeded Native lanes. Require all three cases to pass on the
observable checks above after the change.

## Deferred

All-plate arrangement, automatic arrange decisions, explicit preset
replacement, shrink and height changes, active tower arrangement,
other transforms or failures, export-only actions, and GUI or browser
paths are not part of this slice.
