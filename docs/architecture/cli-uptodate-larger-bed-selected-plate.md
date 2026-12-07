# Translate the saved grid before slicing a selected plate on a larger bed

Upstream: OrcaSlicer v2.5.0, `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

## Scope

Extend the [multi-plate larger-bed port](cli-uptodate-larger-bed-multiplate.md)
to positive `--slice N` on a saved multi-plate BambuStudio-family 3MF.
Keep the same printer identity, positive zero-origin rectangular beds,
unchanged height and exclusion, known saved plate membership, and at least
one larger XY dimension with neither smaller. The existing port limits
multi-plate placement to `--slice 0`; positive selection currently uses
the new grid without translating the saved instances or tower anchors.

## Upstream ordering

- Native passes `plate_to_slice` to `Model::read_from_file`
  (`OrcaSlicer.cpp:1758`). The importer uses it to filter objects by the
  selected plate's membership (`src/libslic3r/Format/bbs_3mf.cpp:2203–2221`).
  Placement therefore does **not** run on an unfiltered copy of the model.
- `OrcaSlicer.cpp:4426–4430` sets `shrink_to_new_bed = 1` for admissible
  XY growth without testing the slice selector. The CLI initializes the
  old grid (`:4452–4453`), loads the plate data and calls `translate_models`
  (`:4699–4713`). `PartPlateList::load_from_3mf_structure`
  (`src/slic3r/GUI/PartPlate.cpp:8537–8552,8690`) creates the plates from
  the saved list, then reloads membership from the imported model. Even
  when the importer filters objects, the plate list retains the original
  grid indices.
- `translate_models` loops over that plate list without testing
  `plate_to_slice` (`OrcaSlicer.cpp:4620–4652,4680–4696`). For each plate,
  move its loaded member instances by `new_origin − old_origin + center_delta`
  in world XY (`PartPlate.cpp:4763–4779,6020–6034`). Shift all present
  stored tower slots by the common plate-local `center_delta`, including
  slots for plates that will not emit G-code. After translation, reset the
  grid to the new dimensions.
- Only the later slice loop skips unselected plates and sets
  `model.curr_plate_index` to the original zero-based index
  (`OrcaSlicer.cpp:6524–6532`). Selection limits output, not the earlier
  larger-bed translation.

On the witness, plate 2's X origin moves from `220 × 1.2 = 264` to
`250 × 1.2 = 300` mm. The model's world shift is `(+51,+10)` mm:
`+51 = (300 − 264) + 15`. Subtracting the new origin preserves the
plate-local shift `(+15,+10)` mm. Both tower slots receive only that
local delta. Neither model Z nor tower enablement changes.

## Rust destination

Use the existing retained native CLI slice placement opt-in in
`crates/ares-core/src/project_slice/cli_plates.rs` and its streaming
counterpart. Remove the restriction that permits multi-plate growth
placement only for `--slice 0`. The opt-in still belongs to retained
CLI slicing, not ordinary preset loading. Keep the saved-bed capture and
post-refresh placement in `profiles/project_refresh.rs::ProjectPresetRefresh::load`
and `project/domain/profile_input/recenter.rs::SavedCliBed::recenter`.
Reuse the existing per-plate world shifts and raw/typed anchor shifts;
keep the one-plate restriction on equal-size exclusion recentering.

Preserve the saved plate index and membership rules in
`project/domain/plate_selection.rs::plate_view` and
`project/domain/import_scope.rs::selected_import_objects`. When forming a
selected view, `selected_import_objects` takes the stored import instances;
those transforms must already include the larger-grid shift. Do not change
which objects the importer retains, move or renumber the selected plate
to grid slot zero, or shift its anchor by a world-space grid delta.

## Observable checks

Use `tests/parity/custom-gcode-overview/two-plates.3mf` with the same
explicit inactive anchor entries as the all-plate witness. The saved build
translations remain `(110,110,5)` and `(374,110,5)`. Run
`--slice 2 --outputdir out model.3mf`. The refresh cases prepend
`--uptodate --uptodate-settings 'machine.json;process.json'
--uptodate-filaments filament.json`. Only `printable_area` differs between
flat machine files; height stays 250 mm and printer identity stays
`Creality Ender-3 0.4 nozzle`.

Require process/report `0/0`, only `plate_2.gcode`, the expected bed,
and a disabled tower. Compare the first inner-wall center, selected tower
anchor, and both full stored anchor vectors in that output.

| Case | Bed (mm) | Plate 2 local center | Plate 2 anchor | Full X / Y vectors |
| --- | --- | --- | --- | --- |
| Larger refresh | 250 × 240 × 250 | `(125,120)` | `(80,90)` | `[30,80]` / `[230,90]` |
| Saved, no refresh | 220 × 220 × 250 | `(110,110)` | `(65,80)` | `[15,65]` / `[220,80]` |
| Equal-size refresh | 220 × 220 × 250 | `(110,110)` | `(65,80)` | `[15,65]` / `[220,80]` |

Run failing-first against official and seeded Native. Before the port,
Ares must publish only plate 2 at the enlarged size, but its local center
is `(74,110)` and both stored slots retain their saved coordinates. Saved
and equal-size controls pass in both lanes. After the port, all three cases
and the existing single-plate and all-plate placement cases must pass.
Whole-file G-code equality is not part of the new contract.

## Deferred

Smaller beds, height changes, multi-plate equal-size exclusion changes,
legacy plate-origin migration, missing or ambiguous memberships, implicit
slot expansion, export-only settings, and GUI or browser behavior remain
outside this slice.
