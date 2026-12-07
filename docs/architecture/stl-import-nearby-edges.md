# Match nearby edges during STL import

Reference: OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).

## Source and scope

`src/libslic3r/Format/STL.cpp:18–40` enables import repair. `TriangleMesh::from_stl`
(`src/libslic3r/TriangleMesh.cpp:196–225`) calls `trianglemesh_repair_on_import`
before ADMesh generates shared vertices. That repair checks exact neighbors,
then tries nearby edges if any are still open (`:104–137`). Normal directions,
normal values and volume follow connectivity repair (`:161–183`).

Port the nearby passes into `crates/ares-core/src/stl/repair/`, sharing them
between `into_triangles` (ordinary import) and `into_closed_triangles` (binary
STL export). The exact-only admission of `crates/ares-core/src/stl.rs::load_closed`
becomes closed-mesh admission after exact or nearby matching. Use the existing
normal and volume passes and keep arrangement, transforms, shared-vertex
indexing and STL serialization in their current owners. Do not use the separate
explicit `--repair` action to make the import succeed.

Include inputs with distinct, noncollinear facet corners whose unmatched
edges close after at most two nearby passes, without creating degenerate
facets or ambiguous final edge neighborhoods. Retain reciprocal neighbors and
facet order. If a candidate stays open or closes to an excluded neighborhood,
do not expose partially moved facets. Keep the existing ordinary-import and
standalone-export behavior for that input. Exact closed imports bypass nearby
matching, and closed remainders that use only one of the existing isolated-facet
or repeated-corner deletion paths keep that behavior.

Defer inputs needing a combination of nearby matching and facet deletion,
weld-created degeneracy, nonmanifold edges and partially repaired open shells.
Do not enable hole filling: the import routine disables it at `:148–159`.
Do not translate Native's out-of-range float-to-`int32_t` casts into saturating
cell keys or admit those cases as repaired.

## Ordered matching

1. Use the original mesh minimum and bounding diameter
   (`deps_src/admesh/stlinit.cpp:310–313,348–367`). The exact pass tracks the
   least edge span measured by the largest absolute component
   (`deps_src/admesh/connect.cpp:54–59`). Start at this `f32` tolerance; if any
   edge remains open after the first pass, start a fresh edge table with
   `tolerance + bounding_diameter / 10000.0f`.
2. Only visit open edges, in facet order and then local edge order. Use the
   facet's coordinates copied on entering that facet's scan. As in
   `connect.cpp:87–113,481–506`, truncate `(vertex − min) / tolerance` to cell
   indices, skip edges with both ends in one cell, and key the two cells in
   lexicographic order, retaining the orientation bit. This is grid-cell
   equality, not a maximum-distance or approximate-vertex comparison.
3. Pair with the first waiting edge with the same key from a different facet,
   and remove the matched entry (`connect.cpp:177–257`). Record the reciprocal
   neighbor and opposite-corner direction before updating coordinates. Compare
   corresponding endpoints in key order. Prefer changing the current facet's
   endpoint only if both of its incident edges are still open; otherwise change
   the waiting facet's endpoint. Use both endpoint decisions from before the
   coordinate writes. Propagate each change along the recorded neighbor fan,
   following the source's direction changes and open-edge or return-to-start
   stop (`connect.cpp:277–425`). A later facet or the second pass sees earlier
   coordinate writes; do not substitute a global weld or recompute a scanned
   facet's edge keys after every pairing.
4. Run the existing normal-direction, normal-value and volume passes on the
   repaired facets and their recorded neighbors. Pass the resulting geometry
   to existing consumers without reordering facets or introducing a separate
   export-only repair algorithm.

## CLI verification

Generate outward-wound binary STL boxes with 12 facets, keeping the same raw
facet order except when one witness reverses a facet. Run the real CLI with
`--arrange 0 --orient 0 --repair=false --export-stls <directory>` (`ares slice`
for the Ares CLI). Require exit 0, the same complete output file list, and all
bytes of each output file to match live Native in both lanes. Keep binary STL
header, normals, signed zeroes, corner order and attributes in the comparison.

| Input | Behavior |
| --- | --- |
| Exact 10 mm cube | Exact neighbors bypass the nearby passes. |
| Same cube, top facet 2 shifted +0.0005 mm in Z | First-pass keys still agree; Native writes the complete exact-cube output. |
| Same shifted top facet with reversed winding | Native closes the edges and fixes winding, with the source's different corner order. |
| Exact 20 × 20 × 10 mm box | Control for the second-pass witness. |
| Same box, top facet 2 shifted −0.0005 mm in Z | Requires the second pass: with the 10 mm first tolerance, `z=10` and `z=9.9995` yield cells 1 and 0, so none of the shifted facet's three edges can pair. The increment is 0.003 mm; both Z cells then equal 0, while X and Y edges still span different cells. Native writes the complete exact-box output, including the shifted facet. |

On the exact-only implementation, both exact controls match; the three
nearby witnesses fail before writing an STL. The test cases require successful
Native and Ares exports and compare live outputs; none treat that rejection
as a passing result.
