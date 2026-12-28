# Root-model volume mesh sharing on export

## Upstream Source Boundary
- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:5247-5260,5277-5357`: `_generate_volumes_new` keys `m_shared_meshes` by the explicit `mesh_shared` part metadata, otherwise by the leaf subobject id. The map is shared by every imported object, including objects whose geometry comes from the root `3D/3dmodel.model` file, so a root model object and a component object that expands the same leaf share one `mesh_ptr`; non-BBL split copies also reuse it.
- `bbs_3mf.cpp:7365-7401`: `_add_model_file_to_archive` reuses an earlier resource whenever `mesh_ptr()` matches and the supported, seam, MMU-segmentation, fuzzy-skin and texture-displacement facet annotations agree. It does not inspect the source model path. A later object whose volumes are all reused still writes its own empty split member (`:7360-7362,7657-7659`) and its parent ID follows the allocated fresh resources.

## Rust Destination Boundary
- `crates/ares-core/src/project/export/mesh_resources.rs` plans sharing from the reader's `mesh_sharing_key`, geometry identity and facet equality without a source-path predicate. The earlier `volume.source_model_path() != MODEL` condition was an obsolete guard from before the reader gave root-model volumes their leaf-object sharing keys; the current reader already assigns those keys and materializes the shared geometry.
- No reader key change is needed: root-model volume keys retain the leaf object id or explicit `mesh_shared` value. The shared plan covers saved, sliced, selection and plain routes identically.

## Included and Deferred Behavior
- **Included:** BambuStudio root-model projects without model settings whose build items expand root objects and components (`three-mf-geometry-import/bambu-future-format.3mf`, `bambu-versioned-components.3mf`), on both `--export-3mf` and `--slice 0 --export-3mf`; the second object references the owner's `/3D/Objects/Object_1_1.model`, carries the `71cb` component UUID suffix and its empty split member, matching Native.
- **Deferred:** nothing new; existing facet-mismatch fresh allocation and route admission remain unchanged.

## Verification
A parity test runs both projects through unsliced and `--slice 0` export and compares every archive member with Native in both lanes.
