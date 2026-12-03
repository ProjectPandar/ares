# Shared collision volumes in first-layer brim clipping

OrcaSlicer 2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`)
resolves `bed_exclude_volumes` in shared mode and distinguishes explicit
collision volumes from legacy `bed_exclude_area` material keep-outs
(`PrintConfig.cpp:14032–14057`). At brim generation it keeps only collision
volumes for the Z-aware subtraction, leaving legacy plate clipping intact
(`Brim.cpp:465–475`).

For a flat-bed print with one physical extruder and one outer-brim object,
subtract the active collision footprints from the plate-frame brim area
**after** existing bed masks and **before** contact retention and path
generation (`Brim.cpp:712–719,726–749`). Use the inclusive Z overlap with
`1e-6` mm tolerance for `[0, max(0, initial_layer_print_height)]`
(`Print.cpp:3063–3066`; `ExclusionVolumeGeometry.cpp:25–63,99–119`). Union
the overlapping footprints and expand the union by the brim-flow clearance:
`(max(0, scaled_width - scaled_spacing) + 1) / 2 + SCALED_EPSILON`, with
integer division in scaled coordinates (`Brim.cpp:55–59`). No active
footprint means no additional subtraction.

The Rust destination is
`crates/ares-core/src/project_slice/gcode_emit/brim/bed_area.rs::clip_plate`.
Reuse the existing `options/bed_exclusion.rs` region resolution; do not
introduce separate settings or reinterpret legacy keep-outs as collision
volumes. `brim/owner.rs::Area::masked` already passes the clipped area to
contact retention and subsequent first-layer path generation. Keep the
existing model/bed placement and use the clipped area for the existing
brim consumers. Other exclusion modes, combined brims, belt printing,
arrangement, support clipping, and travel routing are outside this slice.

## Public output checks

Use a stock-derived Kobra 3 0.4 mm project with a fixed 10 mm cube and a
5 mm outer brim. Compare explicit empty `bed_exclude_volumes` to one
shared rectangle that crosses the brim at the first layer but stays clear
of the model. Change no other project setting or archive member.

Native emits brim extrusion that crosses the rectangle in the control but
not with the volume configured. Check this in both reference modes and
compare both complete Ares outputs (validated project API and `ares slice`)
against their respective Native outputs using the generator-line-only
comparator. Keep the configuration block, motion, and filament statistics
in the comparison.
