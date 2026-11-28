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
