# Draco Mesh Volume, CLI Info Transforms, and Non-STL `--ensure-on-bed` Parity

## Upstream Boundary

- `OrcaSlicer/src/libslic3r/Format/DRC.cpp:95-118` (`load_drc`): constructs `TriangleMesh(std::move(its))` on the decoded Draco vertex positions (caching `m_stats.volume = its_volume(its)` before flipping negative-volume meshes), then calls `model->add_object(object_name.c_str(), path, std::move(mesh))`.
- `OrcaSlicer/src/libslic3r/Model.cpp:2793-2808` (`ModelVolume::center_geometry_after_creation`) & `TriangleMesh.cpp:353-363` (`TriangleMesh::transform`): translates mesh vertices by `-center` (recording `source.mesh_offset = center`) while scaling `m_stats.volume` by `det = 1.0`, preserving the pre-centering `f32` volume on `--info`.
- `OrcaSlicer/src/OrcaSlicer.cpp:4890-5260,6335-6340`: applies ordered CLI transforms (`--rotate`, `--rotate-x`, `--rotate-y`, `--scale`, `--orient 1`, `--ground-*`, `--ensure-on-bed`) to loaded `.drc` models before `--info`, `--export-stl`, and `--slice`.
- `OrcaSlicer/src/OrcaSlicer.cpp:1969-1978,6398-6412`: `--ensure-on-bed --export-stl` loads and grounds all supported direct mesh formats (`.stl`, `.obj`, `.amf`, `.drc`, `.3mf`).
- `OrcaSlicer/src/OrcaSlicer.cpp:5065,6272-6281`: `--ensure-on-bed` lifts every loaded object onto the bed after CLI transforms before slicing, regardless of whether the input was STL, OBJ, AMF, DRC, or 3MF.

## Rust Destination

- `crates/ares-core/src/project/drc.rs` (`read`): after `indexed_winding::flip_if_negative` and before `ProjectVolume::indexed_model_part` centers vertices, compute `crate::its_volume::its_volume(&vertices, triangles.iter().copied())`, store it via `volume.set_stats_volume(pre_center_volume)`, and record the centering shift in `volume.source_provenance.offset`.
- `crates/ares-cli/src/cli_info.rs` (`info_text`): include `"drc"` alongside `"obj" | "amf"` in the single-mesh `merge_inspect` route so `--rotate`, `--rotate-x`, `--rotate-y`, `--scale`, `--orient 1`, and `--ensure-on-bed` run before printing `--info`.
- `crates/ares-core/src/project_slice/inspect_project.rs` (`load_cli_inspect_project_with_options`): dispatch `"drc"` via `CliModel::drc` and `"amf"` via `CliModel::amf` (alongside `"3mf"`, `"obj"`, and STL) so `--ensure-on-bed --export-stl` supports `.drc` and `.amf`.
- `crates/ares-cli/src/direct_stl/context.rs` (`base`) & `crates/ares-core/src/project_slice/cli_stl.rs` (`slice_stl_models_with_load_settings`): propagate `args.ensure_on_bed == Some(true)` through `SlicerContext::with_cli_ensure_on_bed` and combine `context.cli_ensure_on_bed()` with STL-level `cli_ensure_on_bed` so non-STL `CliModel` inputs (`Drc`, `Obj`, `Amf`, `Plain`) ground onto the bed before slicing.

## Included Behavior

- Bit-exact pre-centering `volume = ...` on `.drc --info` (e.g. `OrcaCube_v2.drc`).
- Full transform/orient parity on direct `.drc --info` (`--rotate`, `--rotate-x`, `--rotate-y`, `--scale`, `--orient 1`).
- `--ensure-on-bed --export-stl` parity for direct `.drc` and `.amf` inputs.
- `--ensure-on-bed --slice 0` parity for direct `.drc` (and other non-STL) inputs with rotations/scales.

## Deferred Behavior

- Draco `--export-3mf` (single and mixed-format, unsliced and sliced) is covered in the immediately following slice.
- `ProjectVolume::indexed_model_part` remains the temporary compatibility shell around `TriangleMesh` construction and `ModelVolume::center_geometry_after_creation`.
