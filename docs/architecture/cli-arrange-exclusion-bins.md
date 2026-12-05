# Post-arrange plate admission in CLI global arrangement

Status: specification only. Ares baseline: `a81b262778da8ff56e0d3d98412350d4f09510d3`.
Native oracle: OrcaSlicer v2.5.0, `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

## Boundary and dedupe

The original fixed-exclusion replication hypothesis is **not ported: no observable
effect**. Native's global CLI arrange call defaults to 16 fixed-exclusion bins
(`src/OrcaSlicer.cpp:5688–5727`, `src/slic3r/GUI/PartPlate.hpp:1047–1048`),
whereas the GUI global job passes 36 (`src/slic3r/GUI/Jobs/ArrangeJob.cpp:410–413`).
Native therefore builds 32 fixed items for the stock Anycubic Kobra 3's two legacy
regions, while the old Ares path built 72. The X1C witness reaches the proposed
CLI branch and builds 16 items, matching Native's one-region preset, but its
arranged bed indices and poses are identical to Native and its extra
`plate_17.gcode` is unchanged. The Kobra direct probes also showed no public
output change between the old and proposed Ares counts: both 17 × 20 mm and
17 × 120 mm returned the same exit/result (`206` / `-50`) with identical result
JSON. No output or placement witness justifies changing 36 to 16, so this count
change is out of scope and deferred.

The actual X1C gap is the post-arrange plate rebuild. Native's CLI global branch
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

Implement the Native post-arrange rebuild semantics for the CLI global arrange
route entering `arrange_job/cli.rs::arrange_cli_stl`:

- reload arranged instances in their plate order;
- apply the existing exclusion-aware outside check while admitting instances;
- treat plates with no printable instances as recyclable; and
- recycle trailing empty or non-printable plates with the corresponding plate
  and instance bookkeeping.

Include the GUI route only if it uses this same post-arrange code path; otherwise
preserve its existing behavior and document it as deferred. Do not change the
fixed exclusion replication count, GUI/current-plate counts, permitted plate
count, placement dispatch, unarranged pose handling, or the separate one-bin
`arrange_cfg.excluded_regions` pass inflated by 1 mm
(`src/OrcaSlicer.cpp:5991–5992`). Do not broaden this slice into unrelated
slice-time physical-volume validation.

## Public CLI comparison

Use the stock `Bambu Lab X1 Carbon 0.4 nozzle`, `0.20mm Standard @BBL X1C`,
and `Bambu PLA Basic @BBL X1C` presets. Slice seventeen separate
230 × 230 × 0.6 mm cuboid STLs with `--arrange 1 --slice 0`, without auto
rotation or calibration-region avoidance. The stock corner exclusion is
`[0,18] × [0,28]` mm. Native and Ares arrange the same poses: the part assigned
to bed 16 is centered at `(128,128)` and overlaps the corner. Native's
post-arrange outside check removes it from the printable plate set and recycles
zero-based bed index 16 (`plate_17`), so it emits plates 1–16; Ares currently
retains the extra plate.

Compare against live Native in both official and seeded configurations:
CLI exit status, result JSON, the set of nonempty `plate_<n>.gcode` files, and
the complete ordered G-code of every emitted plate. Normalize only the generator
banner; do not filter, reorder, or truncate the remaining G-code. The witness
must emit no Ares plate 17 after the post-arrange rebuild. With sixteen 230 mm
parts, both engines must retain all 16 plates. With seventeen 210 mm parts,
both must retain all 17 because the centered footprint clears the corner.
These controls distinguish exclusion-aware plate admission from a plate-count
limit. Do not assert internal blocker counts or store a Native golden output.
