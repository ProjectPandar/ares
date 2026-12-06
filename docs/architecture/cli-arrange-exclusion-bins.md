# CLI arrangement blocker domain and post-arrange plate admission

Status: amended specification only. Ares baseline: `a81b262778da8ff56e0d3d98412350d4f09510d3`.
Native oracle: OrcaSlicer v2.5.0, `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

## Boundary and dedupe

The X1C witness takes the Native global CLI arrangement route, which logs
`start N th arranging` at `src/OrcaSlicer.cpp:6010`. The call to
`preprocess_exclude_areas` at `:5727` omits `num_plates`, so the default of 16
from `src/slic3r/GUI/PartPlate.hpp:1048` applies. The implementation in
`src/slic3r/GUI/PartPlate.cpp:7684–7790` copies the legacy region over beds
`0..15`, leaving bed 16 without an unselected blocker. The `i + 1` call at
`src/OrcaSlicer.cpp:5484` belongs to the separate assemble branch gated at
`:5375` and is out of scope. The global route's `arrange_cfg.excluded_regions`
remains a separate one-bed parameter region.

The Ares destination is the CLI/global arrange path in
`crates/ares-core/src/plater/arrange_job.rs:67–68, 227–228, 258–260`, with
legacy per-bed copies implemented by
`crates/ares-core/src/plater/plate_list/arrange.rs:74–105`. Copy legacy blockers
over beds `0..15` for that global CLI pass. `MAX_NUM_PLATES = 36` remains the
nest bed limit. The GUI `ArrangeJob` route is deferred, and the separate one-bed
`excluded_regions` list stays as-is unless a later comparison proves it differs.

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

- construct legacy exclusion blockers over beds `0..15` for the global CLI
  route while retaining `MAX_NUM_PLATES = 36` as the nest bed limit;
- reload arranged instances in their plate order;
- apply the existing exclusion-aware outside check while admitting instances;
- treat plates with no printable instances as recyclable; and
- recycle trailing empty or non-printable plates with the corresponding plate
  and instance bookkeeping.

Preserve the GUI route and document it as deferred; do not port its separate
`ArrangeJob` blocker domain in this slice. Do not change the nest bed limit,
GUI/current-plate counts, permitted plate count, placement dispatch, unarranged
pose handling, or the separate one-bin `arrange_cfg.excluded_regions` pass
inflated by 1 mm. Do not broaden this slice into
unrelated slice-time physical-volume validation.

## Public CLI comparison

Use the existing `x230x17` fixture with the stock `Bambu Lab X1 Carbon 0.4
nozzle`, `0.20mm Standard @BBL X1C`, and `Bambu PLA Basic @BBL X1C` presets.
Run the public CLI with `--arrange 1 --slice 0`, without auto rotation or
calibration-region avoidance, in both official and seeded lanes. The stock
corner exclusion is `[0,18] × [0,28]` mm. The pre-arrange assertion covers the
upstream boundary: Native's global CLI pass and Ares copy the legacy region
over beds `0..15`. The one-bed `excluded_regions` parameter pass remains separate.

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
