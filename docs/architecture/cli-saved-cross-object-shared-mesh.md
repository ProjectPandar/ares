# Cross-object shared meshes in saved unsliced 3MF export

## Boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`). The unsliced
`--export-3mf` path calls `CLI::export_project` with the whole loaded model
(`src/OrcaSlicer.cpp:8081`); it requests `SplitModel|UseLoadedId|ShareMesh`
(`src/OrcaSlicer.cpp:8400`, strategy read at
`src/libslic3r/Format/bbs_3mf.cpp:6330`). A GUI clone shares one mesh pointer
between objects: `Plater::clone_selection` (`Plater.cpp:22529`) -> copy/paste
(`Selection.cpp:3293,3322`) -> `ModelObject::assign_copy` copies the volume,
whose default copy shares `m_mesh` (`Model.hpp:1174,1184`). Save Project
writes the same strategy (`Plater.cpp:16308,20706`).

In the exporter the sharing plan is project-wide (`bbs_3mf.cpp:7365-7400`,
state at `:6234`): volumes are visited object by object; a volume whose
`mesh_ptr()` was already seen **and** whose supported, seam, MMU-segmentation,
fuzzy-skin and texture-displacement facets all equal the owner's
(`:7379-7383`) gets no new resource ID — its component points at the owner's
split path and mesh ID (`:7528-7564`) and its settings part carries the owner
ID (`:8338-8340`), while keeping its own transform, name, matrix and source
records. A split file per object is allocated regardless (`:7360-7362`), so a
fully shared later object's file contains no mesh definitions (`:7657-7659`).
The importer recreates the sharing (`_generate_volumes_new`,
`bbs_3mf.cpp:5247-5260,5277-5357`; `Model.cpp:1443-1454`).

The sliced route already re-emits same-object reuse through
`project/export/mesh_resources.rs`. This slice generalizes that one plan to
multiple objects instead of adding a second dedupe. The unsliced saved route
(`cli-saved-multi-object-export.md`) admitted one plate with one ordinary
part per object but allocated a mesh per part, and refused a Native-written
shared archive because the fully shared object's empty split member was an
unexplained additional member.

## Included

- One project-wide sharing plan keyed by the imported sharing key
  (`mesh_sharing_key`), with geometry identity and equality of the supported,
  seam, MMU-segmentation and fuzzy-skin facet annotations against the owner
  required for reuse (texture-displacement facets have no representation on
  Ares volumes, so that upstream term is vacuous here). A key collision with a
  different geometry aborts the plan; a facet mismatch falls back to a fresh
  resource for that volume, as upstream does (`:7379-7392`).
- The saved unsliced route uses the same plan: reuse consumes no resource ID,
  parent object IDs follow allocated meshes only, each object keeps its own
  split file (empty resources when every volume is reused), components point
  at the owner's path and ID, and part records carry the owner ID with their
  own provenance.
- Load admission: an additional `3D/Objects/*.model` member is dropped before
  the additional-member handling only when it is the empty split file of an
  object whose every volume is an imported reuse of an earlier object's mesh
  (same sharing key, geometry and facets). Every other additional member
  keeps its current treatment.

## Deferred

- Painted shared volumes whose facets differ (fresh resource, as above) and
  the existing painted saved-mesh refusal; multiple parts per object,
  multiple instances sharing across plates, and cross-plate owners on the
  unsliced route.
- Any change to sliced-route admission beyond the shared plan now covering
  the objects it already admitted, and the separate retained-settings
  project-settings refresh.

## Public verification

Generate the shared input at test time with live Native from the tracked
`crosshatch-ordering/control.3mf` seed (no committed Native output), plus the
seed directly. Run both executables with `--arrange 0 --export-3mf` (no
`--slice`) and compare whole archives via `compare_archive_members`:
`3D/Objects/*.model` block unordered, `model_settings.config` object records
unordered, every other member strict. Both lanes, failing-first on the final
tests; the existing sliced shared-mesh cases and the `export_3mf` cohort stay
green in both lanes.
