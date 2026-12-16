# Arachne inner walls under expanded top surfaces

## Native behavior

OrcaSlicer 2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) generates
variable-width walls before clipping them over an exposed top.
`PerimeterGenerator::process_arachne` in `src/libslic3r/PerimeterGenerator.cpp`
(`:2681,2735–2739,2834–2876`) uses this path when one wall on top is enabled,
there are inner walls to generate and the split finds an uncovered top.
`top_fill_replaces_inner_walls` requires positive top shell count, top
surface density and expansion (`:633–640`). In this case, offset the whole
infill contour by `wall_0_inset` for the inner wall generator. Generating
on the non-top area would add inner walls along the split boundary.

`classify_over_top` and `clip_inner_walls_over_top` (`:642–764`) classify
junctions against the original top region. Discard empty lines, keep lines
with no junctions inside, and drop lines with all junctions inside. For a
partial overlap, expand the clipping region by half the perimeter width to
allow for rounded bead ends. Clip the open centerline by difference, carrying
the junction widths through the intersections (`clip_extrusion`, `:321–390`).

A closed loop can split at its first vertex. Reverse pieces as needed and
join endpoints within `SCALED_EPSILON` on both axes, skipping the duplicate
vertex and restarting the scan after each join. If the removal totals less
than two perimeter widths, keep the original line and withhold its footprint
from the top fill. The footprint uses half the line's widest bead. Otherwise
keep pieces with at least two junctions and a length of at least one
perimeter width. Preserve the original inset index and odd-line flag.

## Rust boundary

Under `crates/ares-core/src/project_slice/perimeters`, reuse the predicate
and vertex classification from `top_wall.rs` introduced for [Classic](classic-top-expansion.md).
In `arachne/config.rs` and `arachne/top_surface.rs`, replace the unconditional
subtraction of the top region with the upstream choice of contour. Run
`arachne/top_surface/clip.rs` on the generated inner paths and remove the
retained grazing footprints from top fill before merging the contours.

Keep existing outer wall selection, inset increment, depth renumbering on
the non-clipping path, and ordinary generation when there is no uncovered
top. This port leaves Classic wall reduction, surface detection and the
later expansion of the top surfaces unchanged.

## Live parity

Use Native exports of the tracked X1C wall generator project for partial
clips and joins, the stepped rib for a fully covered line, and the X1C
adaptive cubic bodies for a grazing line. Compare the ordered plates from
both CLIs with identical 0.5 mm overrides, allowing only the generator
line to differ. Check zero expansion on X1C and all walls on the rib.
