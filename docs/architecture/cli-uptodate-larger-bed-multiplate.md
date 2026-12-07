# Translate each saved CLI plate when preset refresh enlarges the grid

Upstream: OrcaSlicer v2.5.0, `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

## Scope

Extend the [single-plate larger-bed port](cli-uptodate-larger-bed.md) to
`--uptodate --slice 0` for a saved multi-plate BambuStudio-family 3MF. Keep
the same printer identity, positive zero-origin rectangular bed shapes,
unchanged height and exclusion, and at least one larger XY dimension with
neither smaller. The instances belong to saved plates with known
membership. Translate each plate's instances in the world frame,
preserving their offsets from that plate's bed center, and translate each
stored tower anchor in the plate-local frame. The witness has explicit
anchor entries for both plates and a disabled tower.

The current one-plate capture guard leaves instances at their saved world
coordinates on a multi-plate refresh, although the slice already uses
the refreshed bed and grid. This is a missing placement step, not a change
to output filenames, plate-origin subtraction in the writer, or smaller-bed
admission.

## Upstream rule

1. Use the saved bed dimensions from `OrcaSlicer.cpp:1899–1909` and the
   current dimensions after the retained merge (`:4350–4354,4373–4376`).
   The admissible larger width or depth selects `shrink_to_new_bed = 1`
   (`:4414–4430`). The part-plate list starts with the old dimensions
   (`:4452–4453`); the CLI loads saved plate membership, then calls
   `translate_models` (`:4699–4713`). This arm does not use the combined
   model/tower bounds of the equal-size exclusion branch.
2. For zero-based plate index `i`, `PartPlateList::compute_origin_using_new_size`
   uses `column = i % columns`, `row = i / columns`, and the 1/5 logical
   gap (`src/slic3r/GUI/PartPlate.cpp:132,6020–6034`). The origin is
   `(column × 1.2 × width, −row × 1.2 × depth)`. In `translate_models`,
   `cur_origin` is the loaded old origin. Compute the new origin using the
   same grid order and new dimensions. With `center_delta = ((new_width −
   old_width)/2, (new_depth − old_depth)/2)`, the world translation on
   each plate is `new_origin − old_origin + center_delta`
   (`OrcaSlicer.cpp:4633–4652`). Apply that XY translation to its member
   instances only, leaving Z unchanged (`:4680–4681`;
   `PartPlate.cpp:4763–4779`, `obj_to_instance_set`).
3. Save the plate-zero offset as `wipe_offset` (`OrcaSlicer.cpp:4648–4649`).
   Add that same **plate-local** offset to each present stored
   `wipe_tower_x/y` slot, including disabled towers (`:4683–4691`). Do not
   add the later plate's origin delta to its anchor. Native then resets the
   plate grid to the refreshed dimensions (`:4696`;
   `PartPlate.cpp:6423–6440`).

For 220 × 220 to 250 × 240 mm, `center_delta` is `(+15,+10)` mm. Plate 1
stays at origin `(0,0)`. Plate 2 sits in column 1: its X origin increases
from `220 × 1.2 = 264` to `250 × 1.2 = 300`. Its world X shift is therefore
`(300 − 264) + 15 = +51` mm, and its Y shift is `+10` mm. The plate-local
model shift and stored anchor shift are both `(+15,+10)` on **both** plates.

## Rust destination

Use the retained CLI slice entry in `crates/ares-core/src/project_slice/cli_plates.rs`
and the saved-bed snapshot in `crates/ares-core/src/profiles/project_refresh.rs`
(`ProjectPresetRefresh::load`). Extend the scoped larger-bed branch of
`project/domain/profile_input/recenter.rs` (`SavedCliBed::recenter`) without
widening equal-size exclusion recentering. Reuse `larger_bed_offset` from
`project/domain/profile_input.rs` and the existing grid helpers
`compute_colum_count` and `plate_origin_at` in
`project/domain/plate_selection.rs` with both old and new dimensions.
Use the loaded `PlateMetadata::instances` membership to apply the correct
world translation before the slice's plate selection and fit. Keep every
present anchor entry aligned in the raw and typed project settings; anchor
indices follow plate order. The existing refreshed plate view supplies
the print-space origin, so no new grid state or writer offset is needed.
The existing single-plate, admission, fit and clearance behavior remains.

## Observable checks

Use `tests/parity/custom-gcode-overview/two-plates.3mf`, Creality Ender-3
0.4 nozzle. In a test copy extend only `wipe_tower_x` from `["15"]` to
`["15","65"]` and `wipe_tower_y` from `["220"]` to `["220","80"]` in
`Metadata/project_settings.config`. The two cube build translations stay
`(110,110,5)` and `(374,110,5)`. With the same archive, process, and filament,
compare `--slice 0 --outputdir out model.3mf` with and without retained
refresh. The refresh cases prepend `--uptodate --uptodate-settings
'machine.json;process.json' --uptodate-filaments filament.json`. Change
only the flat machine `printable_area` between the refresh cases.

Require Native and Ares process/report `0/0` and both `plate_1.gcode` and
`plate_2.gcode`. Compare the effective dimensions, disabled tower, first
`cube10.stl` inner-wall loop center, and stored tower anchor in each
plate's output at emitted G-code precision.

| Case | Bed (mm) | Local loop centers, plates 1 / 2 (mm) | Stored tower anchors, plates 1 / 2 (mm) |
| --- | --- | --- | --- |
| Larger refresh | 250 × 240 × 250 | `(125,120)` / `(125,120)` | `(30,230)` / `(80,90)` |
| Saved, no refresh | 220 × 220 × 250 | `(110,110)` / `(110,110)` | `(15,220)` / `(65,80)` |
| Equal-size refresh | 220 × 220 × 250 | `(110,110)` / `(110,110)` | `(15,220)` / `(65,80)` |

Run failing-first in both official and seeded Native modes. Before the
port, the larger case must succeed and use the new bed on both engines,
but Ares reports local centers `(110,110)` and `(74,110)` and leaves both
anchors saved. The saved and equal-size controls must pass on pose and
output. After the port all three must pass. Whole-file equality is not
required; the equal-size fixture has unrelated footer differences.

## Deferred

Shrinking or height-only changes, multi-plate equal-size exclusion
recentering, positive plate selection of a multi-plate project, older
layout migration, missing or ambiguous plate membership, implicit tower
slot expansion, other printer identities or bed shapes, export-only
settings, and GUI/browser reload are outside this slice.
