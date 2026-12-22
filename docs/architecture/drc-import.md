# Pure-Rust DRC triangle-mesh import

## Status

Accepted for the direct positional `.drc` slice route.

## Source boundary

OrcaSlicer v2.5.0 at `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

| Upstream | Role | Ares destination |
| --- | --- | --- |
| `src/libslic3r/Model.cpp:441-463` | `Model::read_from_file` dispatch; `:462-463` routes `.drc` to `load_drc(input_file, &model)` and `:485-489` adds default instances. | `crates/ares-cli/src/direct_stl/inputs.rs` |
| `src/libslic3r/Format/DRC.cpp:39-104` (`load_drc(path, TriangleMesh *)`) | `DecoderBuffer` over the file; `Decoder::GetEncodedGeometryType` must be `TRIANGULAR_MESH`; `DecodeBufferToGeometry`; named `POSITION` attribute; vertices from `positions->size()` attribute values via `ConvertValue<float>(i, 3, pos)`; faces from `dracoMesh.num_faces()` with `positions->mapped_index(face[k])` guarded by `face[k] < num_points` and `< num_vertices`; `TriangleMesh(std::move(its))`; negative volume flipped (`TriangleMesh.cpp:1479-1496`). | `crates/ares-core/src/project/drc.rs` |
| `src/libslic3r/Format/DRC.cpp:107-124` (`load_drc(path, Model *)`) | Object/volume name = `basename(path)` when `object_name_in` is null; `model->add_object(name, path, std::move(mesh))` (`Model.cpp:607-647`); `add_volume` calls `center_geometry_after_creation` (`Model.cpp:1402-1413`, `:2793-2809`): shift = mesh bbox center in double, mesh translated by `-(float)shift`, volume offset `translate(shift)`; default instance identity (`Model.cpp:805-812`). | `crates/ares-core/src/project/domain/multipart/cli_stl.rs` (`CliModel::Drc`), `ProjectVolume::indexed_model_part` |
| `deps/Draco/Draco.cmake` | Draco 1.5.7 (`27b72ba2d5ff3d0a9814ad40d4cb88f8dc89a35491c0866d952473f8f9416b77`). | `draco-core = "=2.6.0"` |

Existing Ares scaffolding (`CliModel::Obj`, `ProjectVolume::indexed_model_part`,
the `direct_stl` fresh-input dispatch and `CliFailure::invalid_model_input`) is
reused as the temporary compatibility shell for the new `CliModel::Drc` reader;
no Ares-owned pipeline is introduced.

## Decision

1. **Pure-Rust decoder.** Use `draco-core = "=2.6.0"` (Apache-2.0) in
   `ares-core` with decoder-only features (`decoder`,
   `edgebreaker_valence_decode`, `legacy_bitstream_decode`). It contains no
   C/C++ FFI, performs no filesystem or thread operations on the decode path,
   and builds for `wasm32-unknown-unknown`. Apache-2.0 is compatible with the
   workspace's AGPL-3.0 licensing.
2. **Bytes in, volume out.** `crates/ares-core/src/project/drc.rs` decodes a
   caller-supplied `&[u8]` through `DecoderBuffer`/`MeshDecoder` and returns a
   `ProjectVolume`; no filesystem access is added to `ares-core`.
3. **Attribute-value vertex order.** Like `DRC.cpp:67-76`, vertices are read
   from raw attribute values `0..positions.size()` (not point order), and
   face corners are remapped through `positions.mapped_index`. Bounds checks
   match `DRC.cpp:80-91`: a corner whose point index is not below `num_points`
   or whose mapped value is not below `num_vertices` rejects the file.
4. **Orientation and placement.** Signed volume is computed as in
   `TriangleMesh.cpp:1479-1496` (`indexed_winding::flip_if_negative`); a
   negative volume swaps corners 1 and 2. `ProjectVolume::indexed_model_part`
   reproduces `center_geometry_after_creation` (`Model.cpp:2793-2809`), and
   `CliModel::Drc` grounds the instance on the bed exactly like `CliModel::Obj`.
5. **CLI surface.** Fresh positional `--slice` with `.drc` input and loaded
   presets uses `CliModel::drc`; object/volume name is the input basename. A
   decode failure maps to `Loading of a model file failed.` with the input
   path prefix, matching `Model.cpp:493-498` and the `CLI_DATA_FILE_ERROR`
   catch (`OrcaSlicer.cpp:1999-2002`, return -6, exit 250).
6. **Bitstream coverage.** Both Draco mesh encoder settings are accepted:
   Edgebreaker (`-cl 7` / default) and Sequential (`-cl 0`, speed 10), and
   both produce Native-identical vertex/face order and slice output on the
   parity fixtures (Edgebreaker exercises a non-identity `mapped_index`;
   Sequential has identity mapping).

## Included

- Decoding `.drc` triangular meshes with a named `POSITION` attribute,
  including quantized float positions and non-identity attribute mappings.
- Vertex table in attribute-value order, `mapped_index` face remapping,
  out-of-range corner rejection, negative-volume flip, and double-precision
  bounding-box centering with the retained volume transform.
- Object and volume name from the input basename, default instance, on-bed
  placement, and the `Loading of a model file failed.` error shape.
- Edgebreaker- and Sequential-encoded `.drc` inputs.

## Deferred

- `--export-stl` for `.drc` input (remains the typed deferred refusal in
  `export_stl`).
- `--inspect-mesh` and `ares slice` subcommand input admission for `.drc`.
- WASM/plater/GUI import routes and `store_drc` export (`Format/DRC.cpp:126-190`).
- Non-triangular (point-cloud) or non-POSITION `.drc` files are refused like
  `DRC.cpp:45-47,61-64`; their internal `BOOST_LOG_TRIVIAL` diagnostics are not
  reproduced.
