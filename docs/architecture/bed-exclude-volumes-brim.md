# Collision volumes in first-layer brim clipping

## Shared volumes

OrcaSlicer 2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`)
resolves `bed_exclude_volumes` in shared mode and distinguishes explicit
collision volumes from legacy `bed_exclude_area` material keep-outs
(`PrintConfig.cpp:14032–14057`). At brim generation it keeps only collision
volumes for the Z-aware subtraction, leaving legacy plate clipping intact
(`Brim.cpp:465–475`).

In `outer_inner_brim_area`, OrcaSlicer resolves physical extruders per
object and subtracts their active collision footprints from that object's
entries in `brimAreaMap` (`Brim.cpp:687–720`). For a flat-bed print with
one physical extruder, the same shared regions apply to every object.
Subtract the active footprints from each eligible brim owner's
plate-frame entries **after** existing bed masks and **before** contact
retention and path generation (`Brim.cpp:712–720,725–750`). Use inclusive Z
overlap with `1e-6` mm tolerance for `[0, max(0, initial_layer_print_height)]`
(`Print.cpp:3063–3066`; `ExclusionVolumeGeometry.cpp:25–63,99–119`). Union
the overlapping footprints and expand the union by the brim-flow clearance:
`(max(0, scaled_width - scaled_spacing) + 1) / 2 + SCALED_EPSILON`, with
integer division in scaled coordinates (`Brim.cpp:55–59`). No active
footprint means no additional subtraction.

The Rust destination is
`crates/ares-core/src/project_slice/gcode_emit/brim/bed_area.rs`.
`collision_volume_source` selects the shared source without testing the
owner's brim type. `clip_collision_volumes` applies it during plate
clipping. Keep region resolution in `options/bed_exclusion.rs` and pass
the clipped entries to the existing contact retention, claimed-area
subtraction, and path generation.

`Brim.cpp:505–508,581–607,620–625` puts both `OuterAndInner` bands in the
same owner entry. `InnerOnly` and generated or painted ears also use the
same subtraction once they produce an entry. Apply the shared clip to
any emitted plate-frame brim area on a flat bed with one nozzle and
`combine_brims=0`. Do not add a brim-type allowlist or a separate inner
mask. Keep existing area generation and contact retention unchanged.
This does not extend belt, combined-brim, or per-extruder clipping.

## Per-extruder volumes

`get_bed_excluded_regions_by_extruder` resolves the independent region
lists from `extruder_bed_exclude_volumes` in `per_extruder` mode
(`PrintConfig.cpp:14216–14239`). `outer_inner_brim_area` retains collision
volumes, resolves the physical tool set for each owner at layer 0, and
subtracts the active footprints from that owner's entries only
(`Brim.cpp:465–475,670–676,687–720`). A volume assigned solely to a
different tool does not clip the current owner's brim.

Support flat-bed, by-layer brims on multi-nozzle non-Bambu printers with
an explicit, in-range manual filament map and one non-mixed first-layer
wall filament per owner. Select the logical filament from the owner's first-layer walls
((`Print.cpp:3241–3263`), not from the print-wide region used to compute
brim flow. Convert the logical filament to its physical tool through the
existing `bed_exclusion_extruder_for_filament` mapping
(`PrintConfig.cpp:14158–14179`, `ExclusionVolumeGeometry.cpp:120–165`)
and use the per-extruder region list for that tool. Do not union lists
from the other tools. An empty list leaves the owner's brim unchanged.

The per-extruder source selection must not restrict the owner by brim
type. `Brim.cpp:687–720` subtracts each owner's resolved physical-tool
footprints from every emitted entry, including `OuterAndInner`,
`InnerOnly`, and generated or painted ears. Keep the accepted eligibility
boundary and use the same owner-to-tool mapping for every type.

Extend `brim/bed_area.rs::clip_collision_volumes` using the owner
context prepared in `brim.rs` and passed through `brim/owner.rs`. Reuse
the existing region resolver and the shared path's Z filter, clearance,
plate coordinates, and subtraction order. Keep print-wide flow selection,
legacy bed masks, and shared single-nozzle behavior unchanged. Automatic,
layer-dependent, unresolved, multi-wall-filament, and mixed-filament
mapping are outside this slice, as are toolhead-offset volumes, shared
volumes on multi-nozzle printers, combined brims, belt printing,
arrangement, and support clipping.

## Travel avoidance

`bed_exclude_volumes` and `extruder_bed_exclude_volumes` also feed
`ExclusionVolumeTravelAvoidance` (`ExclusionVolumeTravelAvoidance.cpp:430–720`,
`ExclusionVolumeGeometry.cpp`, `GCode.cpp:2858,4690,8397–8428,10435–10620`).
The router keeps only `is_collision_volume()` regions, translates each
extruder space by the plate origin minus that extruder's offset, expands the
union of overlapping footprints by
`max(SCALED_EPSILON, scale_(max(0.05, 0.1 * max_nozzle_diameter)))`, and
shrinks the valid bed by the same clearance with the upstream union fallback.
Legacy `bed_exclude_area` material keep-outs never constrain machine travel.

Routing uses the upstream Z-interval and bounding-box prefilters, leaves
travels unchanged when an endpoint lies inside an active obstacle, and runs
up to `MAX_REROUTE_ITERATIONS = 16` detour replacements around intersected
obstacles. Each detour is checked against the valid bed and all obstacles,
then the final path is simplified and checked again. The router returns the
replacement path only when the result reaches `Status::Rerouted`. Every other
outcome (`Unchanged`, `EndpointInside`, `DetourFailed`, `FinalPathInvalid`,
`IterationLimit`, and the remaining non-rerouted statuses) keeps the original
travel unchanged; `GCode.cpp:10505-10516` only tests `result.rerouted()`, so
slicing continues and the processor path check reports any remaining
intersection as a warning.

Travel integration preserves upstream retraction and planned-lift behavior:
the initial route and `needs_retraction` recomputation, post-retraction wipe
repositioning and second route, explicit-Z detour interpolation, pending
startup positions obtained from the start G-code stream, origin travel,
wipe-tower travels, and toolchange position capture/synchronization
(`GCode.cpp:4690,8397–8428,11054,11472`; `GCodeWriter.cpp:1096–1215`). The
destinations are `motion/exclusion.rs`,
`motion/exclusion/geometry.rs`, `motion/exclusion/geometry/route.rs`,
`motion/exclusion/geometry/route/detour.rs`,
`processor/gcode_reader.rs`, `motion/origin.rs`,
`motion/path/start_travel.rs`,
`motion/path/start_travel/approach.rs`,
`motion/path/start_travel/approach/waypoints.rs`, and
`motion/toolchange_position.rs`. Startup positions reuse the processor's
`MotionState` through the shared `processor/gcode_reader.rs` word scanner and
G28 axis parser instead of a separate parser.

Processor-side collision-volume path checking and its warning reporting are
documented in `docs/architecture/exclusion-volume-path-check.md`; this slice
owns travel routing only.

Public coverage for rerouted travel lives in
`crates/ares-core/tests/exclusion_volume_travel_avoidance.rs` and in the four
Native-backed brim cases
`brim_bed_exclusion::brim_types::hole_volume_preserves_outer_and_inner_brim_parity`,
`brim_bed_exclusion::brim_types::hole_volume_preserves_inner_only_brim_parity`,
`brim_bed_exclusion::per_extruder_types::first_slot_inner_only_brim_matches_native_parity`,
and
`brim_bed_exclusion::per_extruder_types::second_slot_inner_only_brim_matches_native_parity`.
The brim cases compare brim counts and complete generator-line-only output
from both the project API and `ares slice` with Native. The no-detour case
`brim_bed_exclusion::no_detour::no_detour_keeps_original_travel_and_reports_conflict_like_native`
covers a full-width first-layer band that leaves no detour: both engines
keep slicing, match the complete output and `result.json`, and emit the same
processor path-conflict warning on the progress pipe.

Belt-specific collision-volume projection and combined-brim clipping remain
outside this port; the brim-clipping behavior above is unchanged.

## Public output checks

### Shared volumes

Use a stock-derived Kobra 3 0.4 mm project with a fixed 10 mm cube and a
5 mm outer brim. Compare explicit empty `bed_exclude_volumes` to one
shared rectangle that crosses the brim at the first layer but stays clear
of the model. Change no other project setting or archive member.

For the multi-object case, use two fixed, separated 10 mm cubes as
distinct objects with the same presets and outer brims. The shared
rectangle must intersect both brim bands without intersecting either
cube. In both reference modes, verify that Native emits brim extrusion
for both objects and crosses the rectangle at both brims with the empty
volume. With the active volume, both brims must remain and neither may
cross the rectangle. Register the cases under the parity runner module.

Compare both complete Ares outputs (validated project API and
`ares slice`) against their respective Native outputs using the
generator-line-only comparator. Keep the configuration block, motion,
and filament statistics in the comparison.

### Shared volumes across brim types

Use the single-nozzle, by-layer square ring in
`tests/parity/outer-inner-brim/rectangle.3mf` for `OuterAndInner` and
`InnerOnly`. Its brim width is 4 mm and its first layer is 0.2 mm. Use
`tests/parity/validation/kobra3-centered/0.4-outer-only.3mf` with its
brim type set to `brim_ears` for the generated-ear case. For each type,
compare an explicit empty volume with a first-layer rectangle crossing
its brim but clear of the model. The `OuterAndInner` cases target the
inner band in the hole and the outer band separately. Vary only
`bed_exclude_volumes` between cases of the same type.

In both Native modes, check that the empty cases cross their rectangles
and the active cases remove those crossings without removing either
brim band or all ears. For `OuterAndInner`, also verify that the
untargeted band's motions stay unchanged. Register the cases under the
parity runner. Compare brim segment and crossing counts through the
validated project API and `ares slice` against Native. Compare complete
ordered G-code for the empty controls using the generator-line-only
comparator. Do not add exceptions for unrelated output differences.

### Per-extruder volumes

Use a stock-derived dual-nozzle project with two separated brim objects
assigned to distinct physical tools by a manual map. Use the same
first-layer rectangle in three cases: empty lists, rectangle in the first
slot only, and rectangle in the second slot only. Change no other setting
between cases. The rectangle must intersect both untrimmed brim bands
without intersecting either model.

Cover `OuterAndInner` first. Add `InnerOnly` and one ears case only when
the dual-nozzle fixture emits those areas. Check both Native modes. All
emitted brim types must retain positive extrusion in every case. Both
tools cross the rectangle in the empty case. Filling either slot removes
crossings only from the corresponding tool's brim. Check the same
behavior through the validated project API and `ares slice`. Register
the cases under the parity runner module. Keep the existing complete-
output comparisons for shared cases. For per-extruder cases, first
verify a matching empty control with the existing generator-line-only
comparator. Do not mask unrelated G-code differences to make a control
match.
