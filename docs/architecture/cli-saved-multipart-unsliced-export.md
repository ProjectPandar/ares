# Multiple ordinary parts per object in saved unsliced 3MF export

## Boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`). The unsliced
`--export-3mf` path calls `CLI::export_project` with the whole loaded model
(`src/OrcaSlicer.cpp:8081`); it requests `SplitModel|UseLoadedId|ShareMesh`
(`src/OrcaSlicer.cpp:8400`, strategy read at
`src/libslic3r/Format/bbs_3mf.cpp:6330`). A multipart object is a normal GUI
state: `ObjectList::merge(bool to_multipart_object)`
(`src/slic3r/GUI/GUI_ObjectList.cpp:3132`) copies each selected object's
volumes into one object with `add_volume(*volume)` (`:3252`); Save Project
writes the same strategy (`Plater.cpp:16323`).

In the exporter, resources are allocated per volume of each object
(`bbs_3mf.cpp:7365-7400`): every volume gets the next resource ID in its
object's split file (`:7392-7399`), except a ShareMesh reuse, which takes the
owner's path and ID (`:7379-7389`). Components are emitted per volume with
the volume's own transform (`:7527-7564`), mesh definitions skip only reused
volumes (`:7657-7659`), and each `model_settings.config` part carries the
volume's allocated ID (`:8330-8340`), its matrix
`volume->get_matrix() * volume->source.transform.get_matrix()` (`:8362-8364`)
— a product, so an imported archive whose part matrix and component transform
both carry an offset is written back with both applied — its source
provenance, and its own config keys (`:8395-8400`). The importer stores the
metadata matrix as `source.transform` (`:5360-5362`) and creates one volume
per component (`:5212`).

The prior slices admitted one plate with one ordinary part per object on this
route (`cli-saved-multi-object-export.md`, `cli-saved-cross-object-shared-mesh.md`;
their Deferred lists name multiple parts per object) and refused a
Native-written multipart archive at the gate. The sliced route already
admits multipart objects; this slice changes the unsliced route only.

## Included

- One-or-more ordinary (`ModelPart`) volumes per object on the saved unsliced
  route, under the existing admission (one plate, one printable instance,
  translation-only transforms, unpainted meshes). The two exactly-one-volume
  gates — `export_saved` in `project/export/saved_presets.rs` and the
  saved-route check in `MeshResources::for_project`
  (`project/export/mesh_resources.rs`) — become at-least-one; everything
  downstream (per-volume `saved_part` projection, resource allocation in
  `object_entries`) is already generic over parts.
- The saved-route sharing plan covers multipart objects too: a reuse (same
  or cross object) consumes no resource ID and its component and part record
  point at the owner's split path and ID; distinct parts allocate successive
  IDs in the object's split file. Projects with no reuse keep the plan
  absent, so allocation is unchanged there.
- Per-part config metadata is carried from the volume's loaded override:
  `saved_part` emits the volume's extruder override as part metadata only
  when the override is present, mirroring the upstream per-volume config loop
  (`bbs_3mf.cpp:8395-8400`). No default is written where the volume carries
  none.
- The part matrix is the upstream product `transform * source_transform`
  (`bbs_3mf.cpp:8364`) through the existing `model_part` composition, so the
  doubled-offset round-trip of a Native-written multipart archive is
  reproduced byte for byte.
- Plate metadata follows the same loaded-carry rule: a present `bed_type`
  key is stored as `curr_bed_type` at import (`bbs_3mf.cpp:4643-4646`,
  Cool Plate when unparseable) and written back only where that option
  exists (`:8446-8449`), before `filament_map_mode`.

## Deferred

- Non-ordinary volumes on the unsliced route (modifier, support, blocker,
  enforcer and other subtypes), painted facets, parametric shapes, and
  per-part options beyond the extruder override and source provenance.
- Multipart objects with non-translation instance transforms (the saved
  build-transform projection still admits a single volume only).
- Multiple plates, multiple instances per object, and cross-plate ShareMesh
  owners on the unsliced route.
- Any sliced-route admission or parity change, and the separate
  retained-settings `project_settings.config` refresh.

## Public verification

Generate the multipart input at test time with live Native from the tracked
`bed-type-selection/empty.3mf` seed (one object with two ordinary parts; no
committed Native output), plus the seed directly. Run both executables with
`--arrange 0 --export-3mf` (no `--slice`) and compare whole archives via
`compare_archive_members`: `3D/Objects/*.model` block unordered,
`model_settings.config` object records unordered, every other member strict.
Both lanes, failing-first on the final tests; the saved unsliced cohort
(single-part, multi-object, cross-object shared) and the `export_3mf`
cohort show zero P->F in both lanes.
