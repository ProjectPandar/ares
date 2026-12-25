# Recenter a refreshed CLI plate when its bed exclusion changes

Upstream: OrcaSlicer v2.5.0, `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

## Scope

Port the single-plate `shrink_to_new_bed == 2` placement path in
`OrcaSlicer/src/OrcaSlicer.cpp:4539–4713` for a project sliced through the
CLI's `--uptodate` route. This slice covers a BambuStudio-family 3MF on a
rectangular bed with unchanged, positive width, depth, and height, a
nonempty changed `bed_exclude_area`, and a tower present in the refreshed
configuration. It uses the full bed, not a separate shared-extruder
center. The placement runs after refreshing the stored project presets
and before fitting or validating the tower.

The existing all-dimensions-equal path is not sufficient: the refreshed
Snapmaker J1 exclusion moves both the model and tower in OrcaSlicer even
though the bed still measures 324 × 200 × 200 mm. Without that move the
rotated tower remains partly outside the bed and must be rejected.

## Upstream rule

1. Read the saved bed dimensions and legacy exclusion from the embedded
   config and the current values from the refreshed config
   (`OrcaSlicer.cpp:187–191,1899–1909,4350–4354`). `--uptodate` enables the
   unlisted-key refresh (`:2776–2782`). In the equal-size case, a nonempty
   changed exclusion selects `shrink_to_new_bed = 2` (`:4414–4443`).
   A `bed_exclude_area` missing from the file is empty in the saved bed
   (`:187–191,1900`) but has its default point in the current one, so it
   counts as changed. The move itself needs plate data in the 3MF
   (`:4699–4715`): without it the models and the tower stay, and only the
   report of the smaller bed and the arrangement decision remain.
2. `check_plate_wipe_tower` starts from the plate's object bounds. Where
   upstream includes a tower, it uses the plate estimate's width, depth,
   and resolved brim at the **stored** anchor, not the fitted location or
   the later validation polygon (`:4539–4597,4699–4713`;
   `src/slic3r/GUI/PartPlate.cpp:3974–4025`). It merges the two XY corners
   `(x − brim, y)` and `(x + width + brim, y + depth)` in the old plate
   frame. This box is unrotated even when the printable footprint rotates.
3. `translate_models` computes the exclusion span from the first and
   diagonal exclusion vertices. For this branch the target local center
   is `((bed_width + exclusion_width) / 2, (bed_depth + exclusion_depth) / 2)`,
   with the upstream fallback to half the bed extent on an axis where the
   combined bounds exceed the space remaining after the exclusion. The
   translation is the target center in the new plate frame minus the old
   combined bounds center. Apply it to the model instances in XY and
   apply the corresponding plate-local delta to `wipe_tower_x/y`;
   neither the instance Z nor the tower angle changes (`:4628–4633,4654–4689`).
4. Run the existing `--slice` tower fit (`OrcaSlicer.cpp:6480–6512`).
   `src/libslic3r/Print.cpp:1653–1699,1732–1739,2259,5027–5039` rejects an
   estimated rotated footprint when its checked area, including any
   explicit brim, has a nonempty difference from the printable region.
   The generated mesh bottom is checked again at `:5625–5643`. Do not
   change either the acceptance rule or rejection diagnostics to admit
   this project.

## Rust destination

Use the refreshed CLI project boundary in
`crates/ares-core/src/profiles/project_refresh.rs` (`ProjectPresetRefresh`,
`ProjectPresetPolicy::Cli { uptodate: true }`) and its loaded-project
placement call from `project_slice/state.rs`. Compare the saved and
refreshed bed state before the saved values are lost. Apply the placement
on the loaded project before `project_slice/cli_plates.rs` calls
`plater::fit_slice_wipe_tower`. Keep the translated tower values in the
project configuration used by fit, validation, and G-code emission, and
use the existing plate tower estimate in
`crates/ares-core/src/plater/plate_list/wipe_tower.rs` for the pre-fit bounds.

Reuse the common parts of the existing D4 recentering helper
`shrink_to_new_bed_offset` in
`crates/ares-core/src/project/domain/profile_input.rs`: saved/current bed
extents and the center-minus-bounds-center calculation. Reuse its tower
coordinate translation (`shift_wipe_tower`) and `Project::translate_all_instances`
in `crates/ares-core/src/project/domain/placement.rs` where they express the
same rule. The helper currently classifies only dimensional changes and
uses plain object bounds. Extend the shared recentering logic with the
exclusion trigger and the tower-inclusive bounds for this route; do not
route this project through `Project::from_3mf_with_profiles` just to get
placement or change that entry point's existing behavior.

## Observable checks

Use `tests/parity/acceleration-jerk-variants/endpoint-contact.3mf`
(Snapmaker J1 0.4 nozzle) and the same public top-level CLI invocation
against each Native reference. Compare the reports and published output;
read the model path and tower coordinates at G-code output precision.

| Case | Command and expected behavior |
| --- | --- |
| Refreshed placement | `--uptodate --slice 1 --outputdir out model.3mf` succeeds (`0/0`) and publishes nonempty plate G-code. Compare the emitted `wipe_tower_x/y` and the center of the first inner-wall loop of `overhang.stl` with Native. For this project the tower anchor is `(109.514, 136.946)` mm and the loop center is about `(204.514, 26.947)` mm. The base returns `192/−64` without output instead. |
| Saved placement | Omit `--uptodate` from the original input. Both publish plate G-code (`0/0`) with the first model loop centered at `(110, 110)` mm, the saved tower coordinates `(15, 220)` mm, and the tower disabled. |
| Truly off-bed tower | Set only the saved `bed_exclude_area` to the refreshed strip (`312x0`, `324x0`, `324x200`, `312x200`) in a copy of the project and keep `--uptodate`. There is no exclusion change to trigger the move. Both return `192/−64` on Unix, write no plate G-code, and emit the Native diagnostic `Prime tower is partially outside the printable area, and it cannot be printed.` |

Run these checks in the official and seeded Native modes. Confirm the
refreshed placement assertion fails on the base and the two controls
pass before implementing the port. Verify that all three pass after the
port. Status, pose, diagnostic, and output publication are the contract;
whole-file G-code equality is not part of this slice.

## Deferred

GUI/browser reload clamping, multi-plate offsets, older-layout migration,
dimension-changing refresh, shared-extruder centers, other exclusion
geometries, explicit preset replacement, and export-only actions remain
out of scope. Keep the existing fit, clearance, and preset-merge rules.
