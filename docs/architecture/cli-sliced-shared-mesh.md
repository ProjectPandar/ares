# Shared split meshes in saved sliced 3MF exports

## Native ownership

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`)
loads the mesh sharing key in `_BBS_3MF_Importer::_generate_volumes_new`
(`src/libslic3r/Format/bbs_3mf.cpp:5247-5261,5277-5290,5346-5358`).
`ModelObject::add_volume_with_shared_mesh` retains the original mesh pointer
(`src/libslic3r/Model.cpp:1443-1448`). `CLI::export_project` requests
`SplitModel`, `UseLoadedId` and `ShareMesh` for the sliced archive
(`src/OrcaSlicer.cpp:8081-8082,8400`).

`_BBS_3MF_Exporter` keeps one mesh map across objects
(`bbs_3mf.cpp:6234,6330,7354-7401`). A volume reuses the first owner's
path and ID when the mesh pointer and all support, seam, MMU, fuzzy-skin
and texture facet annotations match. A mismatch consumes a fresh ID and
leaves the first owner in the map. A reuse consumes no ID, so the next
parent ID follows only the newly allocated meshes.

Each object still gets a split member. A fully shared object's resources
are empty (`_add_mesh_to_object_stream`, lines 7657-7659). Its parent gets
the shared UUID suffix. Each component keeps its own UUID and transform
and points at the owner's path and mesh ID (`_add_object_components_to_stream`,
lines 7531-7564). The settings part uses the same ID
(`_add_model_config_file_to_archive`, lines 8337-8340).

## Rust boundary

For full saved single-plate slicing, `crates/ares-core/src/project/export/sliced.rs`
already requests `MeshResources::for_project`. Remove the single-object and
multipart restrictions in `mesh_resources.rs`. Use the existing project-wide
plan and its imported key, geometry identity, split-path and facet checks
for ordinary parts. Keep the nonempty model, volume and instance checks.
The existing writer emits the owner's references and every split member.

This change leaves unsliced exports, selected multi-plate exports, minimum
saves, print scheduling and volume admission unchanged. Texture paint and
sharing through nonordinary parts remain outside this slice.

## Verification

Resave tracked projects with live Native and run `--slice 1 --export-3mf`
on the same saved bytes with both CLIs. Cover two objects, three objects,
shared seam paint and a distinct-resource control. Compare the report,
root model, split paths and contents, relationships and model settings.
Allow parallel split member order and the existing complete object-record
permutation in settings. Preset composition and slice statistics have
separate parity tests.
