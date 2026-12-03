# Shared collision volumes in first-layer brim clipping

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
Subtract the active footprints from each outer-only brim owner's
plate-frame entries **after** existing bed masks and **before** contact
retention and path generation (`Brim.cpp:712–720,725–750`). Use inclusive Z
overlap with `1e-6` mm tolerance for `[0, max(0, initial_layer_print_height)]`
(`Print.cpp:3063–3066`; `ExclusionVolumeGeometry.cpp:25–63,99–119`). Union
the overlapping footprints and expand the union by the brim-flow clearance:
`(max(0, scaled_width - scaled_spacing) + 1) / 2 + SCALED_EPSILON`, with
integer division in scaled coordinates (`Brim.cpp:55–59`). No active
footprint means no additional subtraction.

The Rust destination is
`crates/ares-core/src/project_slice/gcode_emit/brim/bed_area.rs::clip_collision_volumes`,
called from `clip_plate` via `brim/owner.rs::Area::mask_entries` and
`Area::masked`. Replace the single-object eligibility check with the
current owner's resolved brim type, not the first object's type or a
project-wide assumption. Keep region resolution in
`options/bed_exclusion.rs` and leave placement unchanged. Pass the clipped
entries to the existing contact retention, claimed-area subtraction, and
path generation. Multi-extruder mapping, other exclusion modes and
brim types, combined brims, belt printing, arrangement, support clipping,
and travel routing are outside this slice.

## Public output checks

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
