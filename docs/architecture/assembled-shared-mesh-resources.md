# Shared mesh resources for assembled 3MF exports

## Boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`). `CLI::export_project` asks for
`SaveStrategy::ShareMesh` on both unsliced and sliced exports (`src/OrcaSlicer.cpp:8400`), and the
writer shares a mesh when the volume's `mesh_ptr()` pointer was already seen and every painting
facet set equals the owner's (`src/libslic3r/Format/bbs_3mf.cpp:6330,7371-7399`). The CLI merge and
assemble loops copy volumes with `add_volume(*v)`, which keeps the shared mesh pointer and only
allocates a new volume ID (`src/OrcaSlicer.cpp:4911-4935`, `src/libslic3r/Model.cpp:926`). The
same pointer rule covers ordinary parts, modifiers, negative volumes, main-model components and
identical mesh-splitting results.

## Ares destination

`crates/ares-core/src/project/export/mesh_resources.rs` plans the project-wide shared resources.
`materialize_meshes` (`crates/ares-core/src/project/domain/shared_mesh.rs`) gives every volume of
one loaded shared mesh the same `Arc<MeshGeometry>`, and `ProjectMesh::geometry_identity()` returns
that pointer. Key the plan by `geometry_identity()` instead of the numeric `mesh_sharing_key()`,
matching `mesh_ptr().get()`. Merge, assemble and assemble-list loading may keep renumbering
`mesh_preparation.key`; that no longer affects export sharing. Two separately loaded copies keep
distinct `Arc` values (including the same STL passed twice and identical meshes without a sharing
key), so their resources stay distinct.

`export/mesh_resources.rs` also drops the `source_model_path() != MODEL` exclusion. A saved BBL
project may carry shared volumes inline in `3D/3dmodel.model`; Native shares them on both unsliced
and sliced routes, so every route must share them too. The plan still compares the supported, seam,
MMU-segmentation and fuzzy-skin facet annotations against the first owner; a differing annotation
allocates a fresh resource and keeps the first owner.

`export/assembled_project_3mf` (`crates/ares-core/src/project/export/assemble.rs`) passes the plan
on both paths: the unsliced `saved_sharing` slot and the sliced `mesh_resources` slot. The object
list is built in project order in both branches, so the plan aligns with the written parts.

## Unit conversion check

Native `--convert-unit` mutates the shared `TriangleMesh` through its shared `shared_ptr`
(`src/libslic3r/Model.cpp:1991-1997,3117-3125`): converted shared volumes keep one pointer and
scale it once per volume iteration. Ares `project/domain/cli_transform/convert_unit.rs` currently
uses `Arc::make_mut` per volume, which splits the shared geometry into distinct `Arc`s; it also
already diverges from Native's shared-stats scaling order. A pointer-keyed sharing plan therefore
does not share converted shared meshes, and a numeric-key plan cannot repair it because the
geometry identity no longer matches. Unit conversion is left unchanged in this slice; it needs a
separate fix in `convert_unit.rs` that preserves shared geometry mutation semantics.

## Other `mesh_sharing_key` readers

- `project/export/geometry/plain_labels.rs` runs only on the plain `--export-3mf` route; the
  multi-input plain path already namespaces keys in `geometry/many.rs`, and the assembled route
  builds parts from provenance rather than `fresh_volumes`. Unchanged.
- `project/export/saved_assets/unsliced.rs` matches loader-computed keys while admitting a saved
  archive; export planning does not change those keys. Unchanged.
- `project/export/source_offsets.rs` seeds offsets on the saved route from loaded keys; the
  assembled route uses part provenance. Unchanged.
- `Project::failed_convex_hull_count` runs during first-3MF admission before any CLI merge or
  assemble. Unchanged.

## Verification

For each assembled-export row, compare the complete unsliced/sliced archive against live Native in
both lanes, and open the exported file once in Native and slice it: the G-code must equal Native
slicing its own exported file. Cover shared and differing-paint controls, repair, scale/rotate,
modifier and negative volumes, two 3MF inputs, 3MF plus STL, same STL twice,
`--slice 0`, and shared inline main-model saved projects. Existing shared-mesh and plate-selection
suites stay green.
