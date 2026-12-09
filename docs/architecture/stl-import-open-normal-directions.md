# Fix normal directions on open STL shells

Reference: OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).

## Import boundary

`Plater::priv::load_files` (`src/slic3r/GUI/Plater.cpp:8962,9835–9842`) calls
`Model::read_from_file`, whose STL branch (`src/libslic3r/Model.cpp:353–354`)
uses `load_stl`. `src/libslic3r/Format/STL.cpp:18–40` enables repair.
After checking nearby edges and removing unconnected facets,
`trianglemesh_repair_on_import` (`src/libslic3r/TriangleMesh.cpp:139–183`)
skips hole filling (`#if 0`) but runs normal direction and value repair even
if open edges remain. Only then does it calculate volume. The repaired
ordered corners flow into shared vertices in `TriangleMesh::from_stl`.

Extend ordinary STL import in `crates/ares-core/src/stl/repair/` to use the
existing normal pass on nondegenerate open shells with exact one- or two-use
edges and at least one linked edge per facet. Include only inputs where the
nearby passes make no match, no facet needs deletion, and the existing
signed-volume calculation after direction repair is nonnegative. Check
connectivity before mutating the authored mesh; if outside this subset,
retain the existing input geometry. Do not report a solid volume for an
open shell. Do not change standalone STL export admission or the behavior
of existing closed, nearby-repaired, or isolated-facet-repaired inputs.

Defer negative-volume open shells and open inputs needing nearby matching,
isolated or degenerate facet deletion, or nonmanifold edge handling. Do not
fill holes, recompute connectivity in a writer, or add a public normal field.

## Direction traversal

Reuse `normals.rs::{fix_directions,reverse_facet,check_normal}` to implement
`deps_src/admesh/normals.cpp:35–65,68–222` on the exact neighbor records.
Start at facet 0, then the first unvisited facet of each remaining component;
use the existing authored-normal seed check. Scan slots 0, 1, 2 and preserve
Native's prepend/pop order and duplicate pending items. Before looking up
or reversing a neighbor, skip a slot with no neighbor (`:158–180`).

Reversal still swaps corners 0 and 1. Skip a missing neighbor when applying
reciprocal `which_vertex_not` updates (`:47–52`), while remapping the local
slots including the open slots (`:54–65`). Do not treat an absent neighbor's
encoded opposite-corner value as a valid link. Preserve reversal rollback
across all visited components when a conflicting edge would reverse an
already visited facet. Recompute normal values after directions as in
`normals.cpp:224–228`. Do not change facet order, corner coordinates, or
boundary edges; only the source local corner swap may change their order.

## CLI verification

Import an outward-wound 10 mm binary STL cube through the real top-level
`--arrange 0 --orient 0 --export-3mf out.3mf model.stl` action. For open
inputs omit zero-based facet 11. The remaining three boundary edges do not
match any other edge in either nearby pass. A reversed input swaps corners
0 and 1 of facet 10 but retains its authored normal. Facet 10 has an open
edge when facet 11 is omitted, so fixing it exercises the missing-neighbor
case during reversal. The open outward mesh has positive signed volume;
no whole-mesh volume reversal is needed to match it.

| Input | Behavior |
| --- | --- |
| Closed outward cube | Existing 12-facet control. |
| Closed cube with facet 10 reversed | Existing repair reverses facet 10 back. |
| Open outward cube | Keep the ordered 11-facet mesh without filling the opening. |
| Open cube with only facet 10's nonseed normal values changed | Same exported mesh as the open outward control. |
| Open cube with facet 10 reversed | Native restores facet 10's direction, leaving the opening untouched. |

Require successful exports and compare all bytes of
`3D/Objects/model.stl_1.model` against live Native in both lanes. Confirm
8 vertices and the expected 11 or 12 facets in Native. Do not sort or
normalize the mesh member. The four controls already match; the open
reversed input differs in the complete member before this repair.
