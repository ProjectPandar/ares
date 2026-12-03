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
`collision_volume_source` selects the shared source using the current
owner's resolved brim type. `clip_collision_volumes` applies it during
plate clipping. Keep region resolution in `options/bed_exclusion.rs` and
pass the clipped entries to the existing contact retention, claimed-area
subtraction, and path generation. Shared clipping remains limited to one
physical extruder.

### Outer-and-inner brims

For flat-bed, by-layer prints with one nozzle and `combine_brims=0`,
admit the explicit `OuterAndInner` brim type to the shared clip.
`Brim.cpp:505–508,581–607,620–625` puts both bands in the same owner
entry. Subtract the footprint from that entry before contact retention,
without changing how either band is generated or using a separate inner
mask. Do not change outer-only or per-extruder eligibility.

Upstream's subtraction (`Brim.cpp:687–720`) has no brim-type condition.
`InnerOnly` and generated or painted brim ears also use it once their
areas reach `brimAreaMap`, with no extra collision logic. Leave their Ares
eligibility unchanged because this case verifies only `OuterAndInner`.
Belt printing and `combine_brims=1` are outside this case.

## Per-extruder volumes

`get_bed_excluded_regions_by_extruder` resolves the independent region
lists from `extruder_bed_exclude_volumes` in `per_extruder` mode
(`PrintConfig.cpp:14216–14239`). `outer_inner_brim_area` retains collision
volumes, resolves the physical tool set for each owner at layer 0, and
subtracts the active footprints from that owner's entries only
(`Brim.cpp:465–475,670–676,687–720`). A volume assigned solely to a
different tool does not clip the current owner's brim.

Support flat-bed, by-layer outer-only brims on multi-nozzle non-Bambu
printers with an explicit, in-range manual filament map and one
non-mixed first-layer wall filament per owner. Select the logical
filament from the owner's first-layer walls
(`Print.cpp:3241–3263`), not from the print-wide region used to compute
brim flow. Convert the logical filament to its physical tool through the
existing `bed_exclusion_extruder_for_filament` mapping
(`PrintConfig.cpp:14158–14179`, `ExclusionVolumeGeometry.cpp:120–165`)
and use the per-extruder region list for that tool. Do not union lists
from the other tools. An empty list leaves the owner's brim unchanged.

Extend `brim/bed_area.rs::clip_collision_volumes` using the owner
context prepared in `brim.rs` and passed through `brim/owner.rs`. Reuse
the existing region resolver and the shared path's Z filter, clearance,
plate coordinates, and subtraction order. Keep print-wide flow selection,
legacy bed masks, and shared single-nozzle behavior unchanged. Automatic,
layer-dependent, unresolved, multi-wall-filament, and mixed-filament
mapping are outside this slice, as are toolhead-offset volumes, shared
volumes on multi-nozzle printers, other brim types, combined brims, belt
printing, arrangement, support clipping, and travel routing.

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

### Shared volumes on outer-and-inner brims

Use `tests/parity/outer-inner-brim/rectangle.3mf`, a single square-ring
object with 4 mm inner and outer brims and a 0.2 mm first layer. Set
shared mode and vary only `bed_exclude_volumes`: empty, a first-layer
rectangle crossing the inner band inside the hole, and a first-layer
rectangle crossing the outer band. Both rectangles must stay clear of
model material.

In both Native modes, check that the empty case crosses both rectangles
and each active case removes crossings only from the targeted band. Both
bands must retain positive-extrusion brim moves. Verify that the other
band's motions stay unchanged. Register the cases under the parity runner
and compare inner and outer brim segment and crossing counts through the
validated project API and `ares slice` against Native. Also compare the
complete ordered empty-case G-code using the generator-line-only
comparator. Do not add exceptions to the comparator for unrelated output
differences.

### Per-extruder volumes

Use a stock-derived dual-nozzle project with two separated outer-brim
objects assigned to distinct physical tools by a manual map. Use the
same first-layer rectangle in three cases: empty lists, rectangle in the
first slot only, and rectangle in the second slot only. Change no other
setting between cases. The rectangle must intersect both untrimmed
brim bands without intersecting either model.

Check both Native modes. Both objects must retain a brim in every case.
Both tools cross the rectangle in the empty case. Filling either slot
removes crossings only from the corresponding tool's brim. Check the
same behavior through the validated project API and `ares slice`.
Register the cases under the parity runner module. Keep the existing
complete-output comparisons for the shared cases. For a complete-output
comparison in the per-extruder cases, first verify a matching empty
control with the existing generator-line-only comparator; do not mask
unrelated G-code differences to make a control match.
