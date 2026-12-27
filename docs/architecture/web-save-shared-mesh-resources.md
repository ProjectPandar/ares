# Shared mesh resources in web Save Project 3MF

## Boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`). `Plater::save_project`
requests `SaveStrategy::SplitModel | SaveStrategy::ShareMesh` (`src/slic3r/GUI/Plater.cpp:16323`)
and calls `store_bbs_3mf` (`Plater.cpp:20706`). `_BBS_3MF_Exporter::_save_model_to_file` shares a
volume's mesh when the `mesh_ptr()` pointer was already seen and every supported, seam,
MMU-segmentation, fuzzy-skin and texture-displacement facet set equals the owner's
(`src/libslic3r/Format/bbs_3mf.cpp:7371-7399`). A reused volume gets no new resource ID; its
component points at the owner's split path and ID and its settings part carries that owner ID
(`:7528-7564,8338-8340`). Each object still receives its own split member, empty when every
volume is reused (`:7360-7362,7657-7659`).

## Ares destination

`crates/ares-core/src/project/export/scene.rs` writes `PlaterSession::save_project` and
`export_project_3mf`. It builds `geometry::Object` parts from `project.objects()` in project order.
Pass `MeshResources::for_project(project, true)` in `write_package`'s saved-sharing slot; the
existing `mesh_resources.rs` plan is pointer-keyed by `ProjectMesh::geometry_identity()` and
compares the four facet annotations, matching `mesh_ptr()` sharing. The scene writer previously
passed `None`, so every shared volume wrote another mesh resource.

## Cut shift

For `multi_groove` objects, `scene::write` shifts each part's local Z vertices by the object's
`cut_mesh_center_shift` and adds the same shift to its instance transform
(`geometry.rs:74-86`, `scene.rs:74-111`). The shift is object-wide, so volumes sharing a source
`MeshGeometry` inside one object remain byte-equal after shifting and can share one resource.
Dovetail cut results materialize each half through `centered_mesh` (`domain/cut.rs:329-359`),
giving each result object a fresh `Arc<MeshGeometry>`, so unrelated objects are not accidentally
grouped. Existing cut-family scene saves and save-reload-slice tests stay green.

## Included

- Web Save Project and `export_project_3mf` share equal pointer-identity meshes across objects and
  within one object, with differing facet annotations allocating fresh resources as upstream does.
- Objects whose volumes are all reused still write their own empty split member; components and
  settings parts reference the owner's path and resource ID.
- Existing scene behavior for names, matrices, provenance, painting, modifiers, plates, instances,
  cut information and project settings is unchanged.

## Deferred

- Texture-displacement paint remains outside scene storage (loader has no facet slots).
- Parametric SVG/emboss/text payloads and unsupported cut sidecars keep their existing refusals.
- The separate unit-conversion `Arc::make_mut` sharing issue recorded in
  `assembled-shared-mesh-resources.md` is unchanged.

## Verification

Save tracked and synthetic shared-mesh projects through `PlaterSession::save_project` and compare
Native re-exports and direct resource graphs against live Native in both official and seeded
lanes. Cover same-object and cross-object sharing, modifier and negative volumes, differing
support paint, and a Native round-trip slice. Existing scene modifier/paint/cut/layer-range tests
and `export_project_3mf` callers stay green.
