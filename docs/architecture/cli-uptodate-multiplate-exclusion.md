# Recenter a selected saved plate after a bed exclusion changes

OrcaSlicer v2.5.0: `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

## Scope

Port the equal-size, changed-exclusion arm of `translate_models` in
`OrcaSlicer.cpp` for a positive `--slice N` on a saved multi-plate
Orca/BBL project refreshed by the top-level `--uptodate` CLI. The bed is
rectangular, zero-origin, and unchanged in width, depth, and height. The
refreshed legacy exclusion is a nonempty rectangle. This slice covers
loaded object bounds without an active wipe tower; stored tower slots
still shift even when the tower is inactive.

## Upstream ordering

1. The selected plate is passed to `Model::read_from_file`
   (`OrcaSlicer.cpp:1757–1768`). The CLI keeps the original plate structure
   and the saved bed/exclusion (`:1899–1909`). It resolves the current bed
   after refreshing presets (`:4350–4382`). A nonempty changed exclusion
   between equal-size beds selects `shrink_to_new_bed = 2` (`:4414–4443`).
2. `check_plate_wipe_tower` takes the loaded object bounds on each original
   plate (`:4539–4570,4699–4713`). `translate_models` gets the exclusion
   span from its first and diagonal vertices, then targets the new plate
   origin plus `(bed extent + exclusion span) / 2` on each axis. If the
   object span exceeds the room remaining beside the exclusion on an
   axis, it uses half the full bed extent on that axis (`:4628–4637,
   4654–4673`). Translate by target minus loaded bounds center in XY only.
3. Use each original slot's local translation for its stored `wipe_tower_x/y`:
   world translation plus old origin minus new origin (`:4675–4696`).
   In a selected import, a slot without loaded objects contributes the
   empty-bounds center. Apply the
   offsets before the arrange selector (`:4713,5051–5066`). The selected
   G-code keeps its original plate index (`:6522–6532`). Packing in
   `libslic3r/Arrange.cpp:1301–1337` is not part of this slice.

## Rust destination

Extend `SavedCliBed::recenter` in
`crates/ares-core/src/project/domain/profile_input/recenter.rs`, called by
`ProjectPresetRefresh::load` after applying refreshed presets. Replace the
single-plate restriction for this arm with the selected import's per-plate
placement. Use the import membership and the original grid; update the
corresponding live/import instance transforms and raw/typed anchor slots
without changing selection or validation. Keep the single-plate tower bounds
and the larger-bed translation semantics unchanged.

## Observable behavior

Derive the fixture from `tests/parity/custom-gcode-overview/two-plates.3mf`.
Keep the `220 × 220 × 250 mm` Ender-3 bed, place the second cube at local
`(70,75)`, and store inactive X slots `[15,65]`, Y slots `[220,80]`.
Run `--slice 2 --arrange 0` in each case. The refresh rows reuse the same
flat process, filament, and machine data except that the changed row
supplies `bed_exclude_area = 0x0,20x0,20x20,0x20`.

| Case | Second cube center | Second anchor | Stored X / Y slots |
| --- | --- | --- | --- |
| Saved, no refresh | `(70,75)` | `(65,80)` | `[15,65]` / `[220,80]` |
| Unchanged refresh | `(70,75)` | `(65,80)` | `[15,65]` / `[220,80]` |
| Changed exclusion refresh | `(120,120)` | `(115,125)` | `[135,115]` / `[340,125]` |

Require a successful process and report, original `plate_index = 2`,
and only `plate_2.gcode`. Compare the whole ordered G-code with the
existing producer-banner normalization in the official and seeded Native
modes. The unchanged and saved cases already match; the changed case
first differs at the first relocated XY move.

## Deferred

Active tower bounds across multiple plates, custom or shared-extruder
beds, per-plate geometry on an all-plates import, forced repacking,
legacy grid migration, and GUI/browser refresh stay out of scope.
