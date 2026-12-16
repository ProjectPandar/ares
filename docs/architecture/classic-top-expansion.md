# Classic inner walls under expanded top surfaces

## Native behavior

OrcaSlicer 2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) decides
which walls to print before `PrintObject::detect_surfaces_type` expands
the top surfaces (`src/libslic3r/PrintObject.cpp:2112–2171`). Generating
inner offsets from the non-top area alone can change gap fill even when
none of those inner loops will print.

In `src/libslic3r/PerimeterGenerator.cpp:619–622,633–672,1540–1553,1722–1737`,
`PerimeterGenerator::process_classic` splits the non-bridge outer outline
when one wall on top is enabled, top shells exist, an upper layer is present
and inner loops remain. With positive top density and expansion,
`top_fill_replaces_inner_walls` selects the full outline for the next offset.
Keep that outline even when `split_top_surfaces` finds no top fills. When
there are fills, subtract the non-top polygons from the outline to get the
region for wall reduction. With replacement disabled, continue from the
non-top polygons as before.

Before nesting, `process_classic` reduces contours and holes at depths above
zero (`:1746–1784`). `classify_over_top` counts vertices strictly inside
the region, excluding boundaries and holes (`ExPolygon.cpp:115–125`).
Keep loops with no vertices inside and drop loops with every vertex inside.
For a partial overlap, keep the whole loop only if the centerline length
inside the region is less than twice the perimeter width.

A loop's footprint lies between offsets by half the perimeter spacing on
either side of its counterclockwise polygon. Exclude the top region from
gaps. Subtract the footprints of retained grazing loops from top fill before
applying overlap. Reclaim dropped footprints outside the top region, less
the coverage of printed gap fill. Add this remainder to both the normal
and the no-overlap infill boundaries (`:2021–2024,2068–2099`).

## Rust boundary

Under `crates/ares-core/src/project_slice/perimeters`, `top_wall.rs` owns
the replacement predicate and vertex classification. `classic/top_split.rs`
selects the next outline and records the reduction region. `classic/onion.rs`
removes it from gaps. `classic/hierarchy/reduction.rs` filters the existing
loop buckets before nesting and passes the kept and reclaimed bands through
`classic/gap_extrusion.rs` to `classic/infill_boundary/geometry.rs`. Reuse
the coverage of the gap extrusions that actually print.

Keep CLI settings, surface detection and the expansion kernel unchanged.
Defer variable-width Arachne clipping to the next port.

## Live parity

Export each tracked project with Native and compare the full ordered plate
with identical CLI overrides. At 0.5 mm use the X1C adaptive cubic bodies,
the K1 fixed surface layer direction project with gap fill, and the stepped
rib with a single fully covered inner loop. Repeat X1C through a second
Native export with the override and slice those bytes in Native, the Ares
API and the Ares CLI. Check X1C at zero expansion and with one wall on top
disabled. Only the generator line may differ from Native.
