# Sliced plain 3MF exports keep shared mesh resources

## Upstream Source Boundary
- `OrcaSlicer/src/libslic3r/Model.cpp:2793-2808`: `ModelVolume` centering
  and the fresh-versus-shared mesh construction rules for loaded volumes.
- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:5247-5290, 5346-5353`: the
  loader keeps one shared mesh pointer for multiple build items or component
  references that reach the same loaded mesh object.
- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:7354-7361, 7365-7401`: the
  writer emits one `3D/Objects/` model resource per shared mesh pointer and
  facet annotation set, and all referencing wrapper objects use that resource
  path and object id.
- `OrcaSlicer/src/OrcaSlicer.cpp:8383-8405`: the sliced CLI export path writes
  the placed plain model with the same writer, including
  `--load-settings` when presets are supplied.

## Rust Destination Boundary
- `crates/ares-core/src/project/export/geometry/ground.rs::placed_plain_model`
  captures each loaded volume's `ProjectMesh` on the exported part.
- `crates/ares-core/src/project/export/mesh_resources.rs::MeshResources::for_clones`
  plans resource reuse from the shared geometry identity and the part's facet
  annotations, mirroring the pointer-based sharing rule of the upstream writer.
- `crates/ares-core/src/project/export/sliced/member.rs::export_sliced_3mf`
  passes the planned sharing table into `write_sliced_3mf_package`, so the
  sliced plain export writes one shared mesh resource file instead of one per
  wrapper object.

## Included and Deferred Behavior
- **Included:** non-BBL plain 3MF inputs with repeated build items for one
  component under `--load-settings --load-filaments --slice 0 --export-3mf`,
  plus the same command with `--ensure-on-bed` or `--arrange 1`.
- **Deferred:** no change to texture-painted meshes or saved BBL project
  member semantics.

## Verification
The parity test slices
`three-mf-geometry-import/{other-components-instances, prusa-components-instances, prusa-future-format, prusa-versioned-components}`
with `tests/parity/bbl-explicit-settings/{machine,process,pla}.json` and
compares the exported `3D/3dmodel.model` resource/component graph with Native
in both official and seeded lanes, including `--ensure-on-bed` and
`--arrange 1`.
