# Mesh repair: process the whole soup in upstream order

## Upstream boundary

`src/libslic3r/MeshRepair.cpp` in OrcaSlicer v2.5.0 (`40ecc66f7`):
`repair_soup` (`:1077-1146`), `take_closed_shells` (`:340-366`),
`extract_group` (`:266-284`), `soup_units` (`:975-1018`) and `repair_unit`
(`:1028-1074`), with the CGAL 6.2.1 connectivity they rely on:
`stitch_borders.h` (`:332-377,564-792,893-1116,1329-1388`),
`Surface_mesh.h` (`:973-1023`), `boost/graph/border.h` (`:247-262`) and
`Euler_operations.h` (`remove_face`, `:520-563`).

Ares tried several repairs one after another on the whole mesh and kept the
first that closed. That gives another result than upstream as soon as a mesh
has more than one part.

## Order

1. Take the closed parts from the indexed input, before any vertex is
   welded. They keep their vertices, even when these coincide with those of
   another part.
2. `modified` is set when triangles remain.
3. One tolerance for everything: `1e-4` of the diagonal of the whole input.
4. Weld and clean all remaining triangles together.
5. Join vertex-connected parts with open edges into a unit when their
   bounding boxes, grown by the tolerance, overlap.
6. Repair each unit: orient, close cracks, remove degenerate faces, rejoin
   split vertices, fill holes, remove degenerate faces, split into shells.
7. A unit that stays open fails the repair of the whole mesh. The caller then
   keeps the input and still succeeds, as upstream does.
8. The taken shells followed by the units, in unit order, go through the flat
   check, the self-intersection step and `resolve_shells` together.

## Ares destination

In `crates/ares-core/src/project/export_stl/repair/`: `soup.rs` holds steps 1
to 5, 7 and 8, and `unit.rs` step 6. Both replace the chain of attempts in
`front.rs`, `resolve.rs`, `points.rs` and `multi/admit.rs`, which are removed.

`surface.rs` holds one unit while its borders change: the edge numbers of
`Surface_mesh`, the border links, and the freed edge and vertex slots. These
numbers can be observed in the output. They decide where a border loop starts,
which edge of a stitched pair remains and so the first corner of a facet, and
the vertex order in a saved 3MF. `cracks/stitch.rs`, `merge_vertices.rs` and
`degenerate.rs` update this state instead of deriving it from the faces.

The STL export route no longer welds equal positions before the repair. It
shares vertices in the way the slicing route does (`stl::index_vertices`).

## Causes of two known differences

- **A closed box with an extra wall of two triangles inside (STL).** The
  export route welded equal positions first, so the wall joined the closed
  box and the box was not taken. The importer gives the wall its own vertices.
  Upstream takes the box and drops the wall as a flat shell: 12 triangles
  instead of 16. Steps 1 and 8 cover this.
- **A flat hole with four edges whose first diagonal already exists.** The
  planar triangulation is rejected, and the general search finds two equally
  good diagonals. The start of the loop decides between them, and the loop
  starts at the border edge with the lowest number. Ares numbered the edges
  again after stitching and so chose the other diagonal. `surface.rs` covers
  this.

## A unit that stays open

A border loop can pass one vertex twice, for example after a collinear facet
at an opening is removed. `triangulate_hole` returns nothing for such a loop.
The fan of `fill_with_fan` (`:751-759`) needs the edge from that vertex to its
centre twice, so one triangle cannot be added. The unit stays open, and step 7
applies.

## Deferred

- Refused as before: holes with more than 100 edges that are not flat, and
  local self-intersections up to 5 % of the faces.
- `orient_with_cgal` (`:255-263`) and `keep_input_orientation` (`:604-633`)
  are not ported. There is no witness: no input is known for which
  `orient_soup` fails. That does not prove it impossible. If a mesh does get
  there, Ares refuses it.
- The count of self-intersections (`:850-862`) still sees only proper
  crossings.
- Filling several nested flat loops as one region (`fill_planar_region`,
  `:677-748`) is unchanged and differs from upstream in two ways. The order of
  neighbouring triangles can be swapped, because CGAL inserts a constraint by
  removing the crossed faces and triangulating both sides again. And when
  upstream cannot add a triangle of the region, it leaves border links behind
  that make CGAL fail, so upstream keeps the whole input. Ares fills the loops
  one by one instead.

## Witnesses

All tests run the CLI and compare the complete output with a live Native run.

`export_stl/repair_units.rs`, exported STL, from an STL and from a 3MF input:

- open, closed, open parts: the taken shell comes first, then the units;
- two open parts in one unit: the larger shell comes first;
- the same box twice, and two boxes sharing a side;
- an open part inside a closed box, removed after it was closed;
- the closed box with an inner wall (STL);
- an edge with four faces;
- a unit that stays open, before and after one that closes;
- boxes that touch along edges, with missing and flipped triangles;
- the flat four-edge hole described above.

`cli_repair_sliced`: complete G-code of four touching boxes, one of them open.
