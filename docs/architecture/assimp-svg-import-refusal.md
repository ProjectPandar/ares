# Typed refusal for unported Assimp and SVG model imports

## Status

Accepted for the direct positional slice route.

## Source boundary

OrcaSlicer v2.5.0 at `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

| Upstream | Role | Ares destination |
| --- | --- | --- |
| `src/libslic3r/Model.cpp:441-463` | `Model::read_from_file` dispatch. `:441-457` routes `.glb`, `.gltf`, and `.fbx` through `load_assimp_textured_model` then `add_textured_mesh_to_model`, replacing a failed import message with `The file format is incompatible and cannot be parsed.` (`:452-455`). `:458-459` routes `.svg` to `load_svg`. | `crates/ares-cli/src/direct_stl/inputs.rs` |
| `src/libslic3r/Format/AssimpImport.cpp:60-93` | `should_flip_uvs` (`.fbx` and `.glb`); `assimp_import_flags` enables `aiProcess_Triangulate`, `aiProcess_GenNormals`, `aiProcess_PreTransformVertices`, `aiProcess_SortByPType`; `configure_importer` removes points and lines, keeps the hierarchy for pre-transform, and configures FBX geometry/material/texture reads with animations, lights, and cameras disabled. | `crates/ares-core/src/slice_error.rs` |
| `src/libslic3r/Format/AssimpImport.cpp:188-227` (`collect_mesh`) and `:281-334` (`load_assimp_textured_model`) | Meshes are concatenated in Assimp scene order; only faces with `mNumIndices == 3` are kept; out-of-range indices fail; meshes without positions are skipped; zero meshes or no valid triangles fail. Materials and textures populate `Model::texture_mesh` (`:229-268`). | deferred |
| `src/libslic3r/Model.cpp:299-316` (`add_textured_mesh_to_model`) | Copies the textured mesh to `indexed_triangle_set`, then calls `its_merge_vertices` (`TriangleMesh.cpp:690-750`: lexicographic coordinate sort with lowest-index duplicate mapping), `its_remove_degenerate_faces` (`:758-771`), and `its_compactify_vertices` (`:773-803`), before `model.add_object` with the input basename. | deferred; basis for the refusal reason |
| `deps/Assimp/Assimp.cmake:1-40` | Assimp v5.3.1 below CMake 3.22 (`SHA256 a07666be71afe1ad4bc008c2336b7c688aca391271188eb9108d0c6db1be53f1`) or v5.4.3 otherwise (`SHA256 66dfbaee288f2bc43172440a55d0235dfc7bf885dda6435c038e8000e79582cb`); only GLTF/OBJ/FBX importers are built and `ASSIMP_NO_EXPORT=ON`. | no Ares dependency |
| `src/libslic3r/Format/svg.cpp:44-45,54-58,67-87,142-307` (`get_svg_profile`) | `STEP_TRANS_CHORD_ERROR = 0.005` and `STEP_TRANS_ANGLE_RES = 1`; `nsvgParseFromFile(path, "mm", 96.0f)` (`:145`); each cubic segment is sampled at 10 fixed points (`:159-181`, step `1/9`) with y negated and adjacent endpoints aliased; points within 0.001 are dropped (`:54`, `:204`); non-gradient paths scale by `1e6`, offset with Clipper miter joins (`strokeWidth/2`, `2.0`, open-square/closed-line, `:225-243`), and union when open; OCCT builds wires/faces with the largest-area wire as the outer profile (`:268-294`) and prisms by height 10 (`:294`). | refusal |
| `src/libslic3r/Format/svg.cpp:309-407` (`load_svg`) | `BRepMesh_IncrementalMesh(shape, 0.005, false, 1, true)` (`:319`); triangulation nodes are transformed by face location and triangles are emitted per face, swapping corners 1 and 2 for `TopAbs_REVERSED` (`:355-386`); one unnamed object receives `part_<n>` volumes; empty results fail. | deferred; basis for the refusal reason |
| `deps/NanoSVG/NanoSVG.cmake:1-10` | SoftFever NanoSVG fork `863f6aa97ef62028126fa2c19bd4350394c2e15e` (`SHA256 8d9c1624ad6518dd6dfa31e4f8dc7da9ec243d88bae595c7a037450617fec851`). | no Ares dependency |

## Decision

Do not approximate either import pipeline. The direct positional `.glb`, `.gltf`,
`.fbx`, and `.svg` routes return a dedicated typed refusal
(`SliceError::UnsupportedModelFormat`) naming the extension and the reason
byte-exact geometry is unavailable:

- `.glb`, `.gltf`, `.fbx`: Assimp's post-processing determines polygon
  triangulation, pre-transform vertex layout, primitive sorting, normal
  generation, and the following `indexed_triangle_set` merge, degenerate-face
  removal, and compactify order. Pure-Rust glTF/FBX readers decode the
  containers but do not reproduce Assimp's processing order or float rounding,
  so geometry and downstream G-code cannot match byte-for-byte.
- `.svg`: NanoSVG's fixed-step Bezier flattening, Clipper's scaled miter
  offset/union, and OCCT's BRep prism plus `BRepMesh_IncrementalMesh`
  triangulation determine vertex, face, and triangle order. Pure-Rust SVG
  crates use different flattening and offsetting and provide no
  OCCT-compatible prism tessellator.

The existing Ares failure shape (`CliFailure::Legacy`, exit 1, stderr
`Error: ...`, no result file) is reused as the compatibility shell; no Ares
importer pipeline is introduced. Textures, UVs, and materials are GUI-side
`texture_mesh` data and do not justify a geometry approximation.

## Included

- Direct positional slice route refuses `.glb`, `.gltf`, `.fbx`, and `.svg`
  after case-insensitive extension lookup, with:
  - `Error: unsupported model format .<ext>: Assimp import pipeline is not
    ported; byte-exact geometry requires Triangulate, PreTransformVertices,
    SortByPType, and vertex merge/compaction` for `.glb`, `.gltf`, `.fbx`.
  - `Error: unsupported model format .svg: NanoSVG/Clipper/OCCT import
    pipeline is not ported; byte-exact geometry requires NanoSVG curve
    flattening, Clipper offset/union, and OCCT prism tessellation` for
    `.svg`.
- Exit 1, empty stdout, no G-code or `result.json` output.
- Native-backed tests verify that Native v2.5.0 accepts `Box.glb`,
  `Box.gltf` (with `Box0.bin`), `cube_with_2UVs.fbx`, and `add.svg` with exit
  0 and normal slice outputs, then assert the documented Ares refusal in both
  official and seeded lanes. Fixtures live under
  `tests/parity/unported-import/`: the Assimp box/FBX test models and the
  upstream `resources/images/add.svg` asset.

## Deferred

- Assimp and SVG geometry import, including `texture_mesh`, UVs, materials,
  and texture-to-color behavior.
- `--export-stl` remains its existing
  `unsupported STL export input format .<ext>: deferred` family refusal
  (exit 254 with `result.json`); `--inspect-mesh`, the `ares slice`
  subcommand, other direct actions, and WASM/plater/GUI routes keep their
  current behavior for these extensions.
- Content-dependent Native diagnostics for unported formats (for example,
  Assimp's `The file format is incompatible and cannot be parsed.` on a
  Draco-compressed GLB or malformed file) are not reproduced; the refusal is
  extension-based before reading the file.
- OBJ, AMF, STEP, and DRC routes are outside this change and remain
  unchanged.
