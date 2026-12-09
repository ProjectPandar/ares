# 3MF entry sizes for large meshes

## Source boundary

Match entry admission in OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`). File and line citations below refer to that revision. The Rust destinations are `crates/ares-core/src/project/xml{.rs,/role.rs}` and `crates/ares-core/src/project/archive{.rs,/central.rs,/limits.rs}` and their import call sites. Project-settings JSON uses a separate configuration reader and does not go through either capped JSON role.

### Document readers

| Ares role | OrcaSlicer reader and size rule |
| --- | --- |
| `Model` | `src/libslic3r/Format/bbs_3mf.cpp`, `_BBS_3MF_Importer::_extract_model_from_archive` (2651–2698) and `ObjectImporter::_extract_object_from_archive` (6103–6148): entry size must be nonzero; the decompression callback passes only the current chunk length to `XML_Parse`. The legacy `_3MF_Importer::_extract_model_from_archive` in `src/libslic3r/Format/3mf.cpp` (1000–1043) has the same size rule. This applies to both the main model and Production Extension object parts, including Ares model identity reads. |
| `Relationships` | `bbs_3mf.cpp` (1859–1877, 2594–2648): root and model relationships go through `_extract_xml_from_archive`; reject empty entries and sizes above `INT_MAX`, because `XML_GetBuffer` and `XML_ParseBuffer` take a signed `int` byte count. |
| `ModelSettings`, `SliceInfo` | `bbs_3mf.cpp` (2087–2111): both use `_extract_xml_from_archive` with the same nonempty and `INT_MAX` constraints. |
| `CutInformation`, `LayerConfigRanges` | `bbs_3mf.cpp`, `_extract_cut_information_from_archive` (2718–2730) and `_extract_layer_config_ranges_from_archive` (3053–3065): empty entries are not parsed; otherwise the entry goes into a `size_t`-sized string and `pt::read_xml`, without the Expat whole-buffer ceiling. |
| `ContentTypes` | `bbs_3mf.cpp`, `_load_model_from_file` (1860–1877, 1993–2135) does not read `[Content_Types].xml`; `_add_content_types_file_to_archive` (6934–6954) writes it. No upstream document-size ceiling to apply. Keep Ares' OPC content-type validation. |
| `FilamentSequences` | `bbs_3mf.cpp`, `_extract_filament_sequence_from_archive` (3500–3515): rejects an empty entry; otherwise extracts to a `size_t`-sized string and parses JSON without a fixed document-size ceiling. |
| `Plate` | `bbs_3mf.cpp` (2128–2131, 2966–2988, 7045–7059) extracts a nonempty plate JSON entry to disk via `_extract_file_from_archive`; `src/slic3r/GUI/PartPlate.cpp` (5600–5615, 8682–8685) reads that file through a JSON stream. No fixed JSON document-size ceiling. |

Replace the common 64 MiB document ceiling with the whole-buffer Expat ceiling only for its three roles. Remove the shared 64 MiB decoded-text total: none of these readers applies a project-wide decoded-text total. Preserve effective empty-document parsing errors in Ares; align upper-size admission, not caller-specific error recovery for absent or malformed optional metadata. Keep XML depth, attributes, namespace, character, and entity validation in the existing traversal. Do not add a pass or a fallback.

### ZIP reader

`bbs_3mf.cpp` (1842–1847, 1993–1994, 2533–2558) opens and enumerates a file-backed ZIP and looks up each entry's stat. `src/libslic3r/miniz_extension.cpp` (78–85, 119–122) delegates `open_zip_reader` to `mz_zip_reader_init_cfile`; the stream overload calls `mz_zip_reader_init` (`bbs_3mf.cpp`: 1603–1622). Both delegate to `mz_zip_reader_read_central_dir` (`deps_src/miniz/miniz.c`: 3860–3875, 3995–4030).

| Ares archive rule | Upstream behavior |
| --- | --- |
| 256 MiB expanded per entry | `mz_zip_file_stat_internal` reads ZIP64 compressed and expanded sizes as `u64` (miniz.c: 4207–4225). Model extraction uses `mz_zip_reader_extract_to_callback` (`bbs_3mf.cpp`: 2697, 6147); miniz uses bounded chunks and checks the actual expanded byte count against the declared size (miniz.c: 4650–4662, 4722–4789). Whole-buffer readers use the size accepted by their destination; no common 256 MiB ceiling. |
| 1 GiB total expanded bytes | `mz_zip_reader_read_central_dir` validates directory size and archive ranges (miniz.c: 3625–3671, 3768–3789). Extraction is entry-by-entry, with no aggregate expanded-size budget. |
| 4,096 entries | ZIP64 entry counts and directory byte size must fit in `u32`; the directory must fit in the archive and have room for the declared count of fixed central headers (miniz.c: 3123, 3625–3660). Use those structural bounds, not the 4,096-entry ceiling. |
| 1,000:1 expansion ratio | miniz rejects inconsistent stored sizes or a nonzero expanded size with no compressed data in central records (miniz.c: 3767–3774); callback extraction checks payload range, expanded size, and CRC (miniz.c: 4640–4650, 4754–4789). It does not compare the compression ratio. |

Preserve entry range, declared-size, CRC, path, and compression validation. Keep numeric conversions and allocation within platform representation. Streaming Ares parsing and changes to other ZIP/XML validation are outside this size-admission change.

## Public behavior to verify

Generate closed tessellated tile meshes at test time, with ordinary coordinates, no padding, and no stored large fixture. The same archive feeds the Ares CLI, each OrcaSlicer CLI lane, and the browser's 3MF import (`createPlaterSessionWithProfiles`). Expect both CLIs to produce a nonempty slice and the browser to open the project. Measure peak WASM linear memory in the browser, and report any limit reached separately from file-format admission.

| Fixture | Object XML | Compression ratio | OrcaSlicer CLI, official / seeded |
| --- | ---: | ---: | ---: |
| A | 75,214,190 bytes | 8.83:1 | 6.825 s / 5.475 s |
| B | 293,578,995 bytes | 9.19:1 | 20.664 s / 21.274 s |

B took about 11 s to generate. The current Ares CLI and web app reject A at model XML admission and B at ZIP entry admission.

## Mesh expansion and layer planning

The entry readers admit large geometry before the importer builds objects. Bound each subsequent stage as OrcaSlicer v2.5.0 does; do not budget unrelated counts together.

| Ares boundary | OrcaSlicer path and rule | Ares behavior |
| --- | --- | --- |
| `EXPANDED_MODEL_LIMIT`, `project/load/assemble.rs` and `assemble/volumes.rs` | `src/libslic3r/Format/bbs_3mf.cpp` appends vertices and indexed triangles in `_handle_start_vertex` and `_handle_start_triangle` (3984–4054) or the Production Extension equivalents (5860–5928). `_generate_volumes_new` resolves shared meshes and validates triangle indices and finite vertices when constructing geometry (5275–5347). No sum of vertices and triangles is used as an admission limit. | Remove the mesh contribution and the common one-million-item project budget. Retain finite-coordinate and index validation, actual numeric representation checks, and existing mesh preparation. |
| Component occurrences, also counted by `EXPANDED_MODEL_LIMIT` | `_BBS_3MF_Importer::_generate_current_object_list` (5171–5209) guards cycles and acyclic fan-out by counting at most 100,000 queued **child references per expansion**. It omits the seed root, counts repeated references, and rejects before enqueue. Its callers (2149–2158, 2256–2258) run it per object expansion; top-level build items create instances separately (4133, 4361–4444). | Count child occurrences from the actual importer queue, resetting for each root expansion, and check before enqueueing that node's children. Keep the existing explicit cycle check. BBS build-instance alias recursion is commented out (4408–4421, 4453–4460); the legacy importer has its own active depth-10 recursion rule (`3mf.cpp`: 1926–1966), not the BBS component-queue rule. Do not introduce a BBS depth ceiling. |
| `DENSE_SLOT_LIMIT`, `project_slice/raw_intersections.rs` | `src/libslic3r/PrintObjectSlice.cpp` passes all or filtered Z planes to each volume, restores dense positions only for a participating volume, and drops empty volumes (109–169, 226–264). `src/libslic3r/TriangleMeshSlicer.cpp`, `slice_mesh` (1997–2038), builds per-mesh intersection lines and loops for the supplied planes. No project-wide sum of `layers × volumes` is checked. | Remove the aggregate slot check. Retain actual per-volume slicing, range validation, cancellation, and ID representation checks; no new up-front pass or fallback. |
| `MAX_PLANNED_LAYERS_PER_PROJECT`, `project_slice/{planning,layers}.rs` | `src/libslic3r/Slicing.cpp`, `generate_object_layers` (820–878), appends Z pairs until the object's height is reached. `PrintObjectSlice.cpp` `new_layers` (82–106) constructs that object's layers; the caller does this per print object (904–907). No project-total layer count is enforced. | Remove the shared project layer counter. Preserve finite and forward-progress checks, layer-profile and physical print-height validation, and representable IDs. |

Both tiles have one component reference and one build instance. Their vertex-and-triangle counts together are 1,756,082 and 6,627,602 respectively; those counts, not occurrence depth or fan-out, trigger the old aggregate. The two later layer and slot ceilings are not approached by these short single-volume tiles. The topology guard in `mesh_slicer/topology.rs` checks numeric edge-ID representation, not an arbitrary mesh count; OrcaSlicer's `its_face_edge_ids_impl` uses integer face and edge IDs in `src/libslic3r/TriangleMesh.cpp` (582–628). Leave it and XML/package structural validation unchanged.

Verify the same generated projects end to end: use the standard complete G-code comparison against both OrcaSlicer CLI lanes, and check app import without an error. Measure the browser's peak linear memory without making it a test threshold; report any other divergence as a separate finding.
