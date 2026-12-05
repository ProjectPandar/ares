# CLI arrangement blocker domain and post-arrange plate admission

Status: amended specification only. Ares baseline: `a81b262778da8ff56e0d3d98412350d4f09510d3`.
Native oracle: OrcaSlicer v2.5.0, `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

## Boundary and dedupe

The upstream blocker boundary is the Native CLI per-plate arrange loop, not a
single global fixed-bin constant. In `src/OrcaSlicer.cpp:5394–5397`, the CLI
iterates the plate loop index `i`; at `:5484` it calls
`preprocess_exclude_areas(..., i + 1)`. `src/slic3r/GUI/PartPlate.cpp:7684–7790`
then copies every legacy exclusion region over beds `0..i`. The same CLI call site
logs the inputs and invokes direct arrangement at `:5516–5537`. On the existing
X1C witness the final pass has `i = 15`, so Native supplies 16
`ExcludedRegion0` blockers on beds `0..15`; bed 16 has no unselected blocker.
The separate `arrange_cfg.excluded_regions` pass at `:5516–5517` remains a
one-bed configured parameter region and is not changed by this boundary.

The Ares destination is the CLI/global arrange path in
`crates/ares-core/src/plater/arrange_job.rs:67–68, 227–228, 258–260`, with
legacy per-bed copies implemented by
`crates/ares-core/src/plater/plate_list/arrange.rs:74–105`. The included behavior
is to carry the Native CLI loop index into the blocker construction and copy
legacy blockers over beds `0..i` (equivalently `num_plates = i + 1`) for that
CLI pass. `MAX_NUM_PLATES = 36` remains the nest bed limit/cap; this amendment
does not replace or lower that limit. The GUI `ArrangeJob` route is deferred,
and the separate one-bed `excluded_regions` list stays as-is unless a later
comparison proves it differs.

The actual downstream X1C gap is the post-arrange plate rebuild. Native's CLI global branch
calls `rebuild_plates_after_arrangement()` after applying the identical arrange
poses (`src/OrcaSlicer.cpp:6089–6093`). Its default
`recycle_plates = true` is declared at `src/slic3r/GUI/PartPlate.hpp:1117`.
The rebuild reloads objects (`src/slic3r/GUI/PartPlate.cpp:7490–7520`), and
`add_instance` performs the exclusion-aware `check_outside`
(`:4516–4615`, `:4667–4700`). `has_printable_instances` then reflects the
outside set (`:4960–4981`), and the rebuild removes trailing empty or
non-printable plates (`:8374–8405`). The X1C part assigned to bed 16 overlaps
the corner exclusion, so Native marks that instance outside and recycles zero-based
bed index 16 (`plate_17`), leaving 16 printable plates.

Ares already has the reusable exclusion-aware outside implementation from the
A2b2/A2c2 slices in `crates/ares-core/src/plater/plate_list/outside.rs` and its
call-facing `plate_list/extruders.rs`. The missing seam is the arrange rebuild:
`crates/ares-core/src/plater/arrange_job/finalize.rs:53–100` clears, creates,
moves, and reloads plates, while
`crates/ares-core/src/plater/plate_list/arrange.rs:284–303` reloads membership
using the bed-box intersection at `:203–209`. That reload does not invoke the
outside check or recycle non-printable trailing plates. The implementation
slice is therefore the post-arrange plate-admission/recycling seam, not the
fixed blocker replication count.

## Implementation scope

Implement the Native CLI arrangement and post-arrange rebuild semantics for the
route entering `arrange_job/cli.rs::arrange_cli_stl`:

- construct legacy exclusion blockers over beds `0..i`, with `i` the CLI plate
  loop index, while retaining `MAX_NUM_PLATES = 36` as the nest bed limit;
- reload arranged instances in their plate order;
- apply the existing exclusion-aware outside check while admitting instances;
- treat plates with no printable instances as recyclable; and
- recycle trailing empty or non-printable plates with the corresponding plate
  and instance bookkeeping.

Preserve the GUI route and document it as deferred; do not port its separate
`ArrangeJob` blocker domain in this slice. Do not change the nest bed limit,
GUI/current-plate counts, permitted plate count, placement dispatch, unarranged
pose handling, or the separate one-bin `arrange_cfg.excluded_regions` pass
inflated by 1 mm (`src/OrcaSlicer.cpp:5516–5517`). Do not broaden this slice into
unrelated slice-time physical-volume validation.

## Public CLI comparison

Use the existing `x230x17` fixture with the stock `Bambu Lab X1 Carbon 0.4
nozzle`, `0.20mm Standard @BBL X1C`, and `Bambu PLA Basic @BBL X1C` presets.
Run the public CLI with `--arrange 1 --slice 0`, without auto rotation or
calibration-region avoidance, in both official and seeded lanes. The stock
corner exclusion is `[0,18] × [0,28]` mm. The pre-arrange assertion covers the
upstream boundary: Native's CLI pass copies the legacy region over beds `0..i`
(`i=15` on this witness), while Ares must use the corresponding CLI domain; the
one-bed `excluded_regions` parameter pass remains separate.

The part assigned to bed 16 is the placement witness: the current Native
baseline has no bed-16 blocker and logs the centered translation `{128,128}`,
while the Ares trace's bed-16 blocker shifts the local pose to clear the
inflated corner (`X=20..250`). After the upstream blocker-domain correction,
the post-arrange outside check must remove the non-printable instance and
recycle zero-based bed index 16 (`plate_17`), so both engines emit plates 1–16.

Compare whole bytes in both lanes: CLI exit status, result JSON, the set of
nonempty `plate_<n>.gcode` files, and the complete ordered G-code of every
emitted plate. Normalize only the generator banner; do not filter, reorder, or
truncate the remaining G-code. With sixteen 230 mm parts, both engines must
retain all 16 plates. With seventeen 210 mm parts, both must retain all 17
because the centered footprint clears the corner. These controls distinguish
exclusion-aware placement/admission from the unchanged 36-bed nest limit. Do
not store a Native golden output.
