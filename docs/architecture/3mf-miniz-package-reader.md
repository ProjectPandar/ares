# 3MF package reading follows miniz, not extra container rules

OrcaSlicer 2.5.5 (`3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a`) opens 3MF files
through miniz (`deps_src/miniz/miniz.c`: `mz_zip_reader_locate_header_sig`,
`mz_zip_reader_read_central_dir`, `mz_zip_reader_file_stat`,
`mz_zip_reader_extract_to_mem_no_alloc`). Ares currently re-implements a
stricter ZIP preflight in `project/archive/central.rs`, `local.rs`, and `path.rs`
and then parses the same bytes again with the `zip` crate. That rejects or
changes otherwise ordinary packages: directory entries, free-form member names,
bytes after the end record, duplicate case spellings, and members whose local
header or extraction-only metadata differs.

## Original reader behavior

- `mz_zip_reader_locate_header_sig` scans the last ~64 KB backwards for
  `PK\x05\x06` and only requires the record plus enough trailing bytes
  (`miniz.c:3505-3549`). It does not require the EOCD comment length to end at
  the file end. Up to ~64 KB of bytes may follow the record; beyond that the
  record is not found.
- `mz_zip_reader_read_central_dir` (`:3551-3801`) validates the EOCD/ZIP64
  ordering, total/on-disk counts, disk numbers, central-directory bounds, each
  central header size/signature, the method-0 size rule, the 32-bit compressed
  payload bound (`local_ofs + 30 + comp_size <= archive_size`), bit 0x2000
  masking, and bounded header lengths. It does not reject duplicate names,
  arbitrary path text, directory entries, unknown methods, bit 0/6/5
  encryption flags, wrong CRCs, conflicting local headers, or trailing central
  bytes. `file_stat` copies at most 511 filename bytes into a NUL-terminated
  buffer (`:4154-4158`) and resolves ZIP64 extra fields only when needed.
- Extraction (`:4390-4531`) returns success empty for a directory or a
  zero-compressed-size member before reading the local header. Otherwise it
  rejects encryption bits 0/6/5 and methods other than stored/deflate, reads
  only the local header signature and name/extra lengths to find the payload
  start (ignoring local method/flags/CRC/size/filename), verifies the payload
  bound, then checks CRC and (for deflate) the exact uncompressed size. Thus an
  unknown method/encryption/wrong CRC only affects a member that is actually
  extracted.
- `bbs_3mf.cpp:1992-2136` walks every central entry by index and dispatches
  every case-insensitive match of a known member name (`iequals` / prefix
  matches), after skipping `..` path-traversal names. The name used there is
  the `file_stat` filename with `\` replaced by `/` (no percent decoding, no
  dot normalization, no leading-slash normalization). Failures in optional
  sidecar extractors are recorded but do not fail the model load; model and
  model-settings failures do. Named model and relationship lookup goes through
  `mz_zip_reader_locate_file_v2` (`miniz.c:4249-4258,4317-4388`), which compares
  the full raw central filename ASCII case-insensitively using a heap-sorted
  index and binary search. Relationship targets are therefore literal raw
  text after one leading `/` is stripped (`bbs_3mf.cpp:2534-2546,5161-5167`).
- Ares member names must become one simple raw `PackagePath` rule: UTF-8 raw
  text, no percent decoding, no validation/normalization, with only the
  loop-visible `\` -> `/` and the 511-byte/NUL `file_stat` truncation. Lookup
  paths preserve raw target text and strip one leading `/`. No reader keeps a
  second exact-name comparison.

## Original probe table

The original was run with `--debug 0` on `saved.3mf` with each oddity (`info`,
`slice 1`, `export-3mf` exit statuses):

| Case | info | slice 1 | export-3mf |
|---|---:|---:|---:|
| baseline | 0 | 0 | 0 |
| directory entries (`Metadata/`, `3D/`, `Auxiliaries/`, `Extra/`; DOS/Unix attrs; first/last) | 0 | 0 | 0 |
| ordinary names (`part #1.png`, `50% infill.png`, `what?.png`, `100%.txt`, `a%zz.txt`, `%2F.txt`, `c:/x.txt`, `http://a/b.txt`, `./dot.txt`, `../out.txt`, `Metadata/../up.txt`, `Metadata//double.txt`, `a\b.txt`) | 0 | 0 | 0 |
| 64 NUL bytes appended | 0 | 0 | 0 |
| 60,000 bytes appended | 0 | 0 | 0 |
| 70,000 bytes appended | 250 | 250 | 250 |
| every member prefixed with `/` | 250 | 250 | 250 |
| second case spelling of `Metadata/model_settings.config` (same content) | 250 | 250 | 250 |
| second case spelling of `Metadata/custom_gcode_per_layer.xml` (same content) | 0 | 0 | 0 |
| second case spelling of `Metadata/layer_config_ranges.xml` (same content) | 0 | 0 | 0 |
| same raw name twice (unknown extra member) | 0 | 0 | 0 |
| second case spelling of root `3D/3dmodel.model` | 0 | 0 | 0 |
| unknown method / encryption flag / wrong CRC on unread slice-info member | 0 | 0 | 0 |
| unknown method / encryption flag / wrong CRC on unknown extra member | 0 | 0 | 0 |
| unknown method / encryption flag / wrong CRC on `Metadata/project_settings.config` | 0 | 205 | 0 |
| unknown method / encryption flag / wrong CRC on `Metadata/model_settings.config` | 250 | 250 | 250 |
| unknown method / encryption flag / wrong CRC on root model | 250 | 250 | 250 |
| unknown method / encryption flag / wrong CRC on optional sidecars (layer profile/ranges, brim, cut info, custom gcode, embedded preset) | 0 | 0 | 0 |
| unknown method / encryption flag / wrong CRC on `_rels/.rels` | 250 | 250 | 250 |
| unknown method / encryption flag / wrong CRC on `3D/_rels/3dmodel.model.rels` | 0 | 250 | 0 |
| local header name/method/flags/CRC/size differ from central | 0 | 0 | 0 |
| entry count +1 or -1 in EOCD | 250 | 250 | 250 |
| garbage bytes between locals, inside central-directory tail, or text in front | 0 | 0 | 0 |

## Design

Replace the preflight/second parse with one `ProjectArchive` built directly
from the input bytes in `project/archive.rs` and `central.rs`: locate the EOCD
with miniz's backward scan, parse and validate the EOCD/ZIP64/central directory
with miniz's checks, retain the central entries in archive order with raw names
and offsets, and resolve ZIP64 sizes when an entry is read. `locate` ports
miniz's ASCII case-insensitive heap sort and binary search over raw central
names. `read` extracts the located index through miniz's directory/zero-size,
encryption, method, local-header-length, payload-bound, decompression, CRC and
size rules; stored payloads are bounded slices and deflated payloads use
`miniz_oxide` with an output cap derived from the declared uncompressed size
(no allocation from an unchecked header number). Delete `local.rs` and the
strict path normalization; `PackagePath` becomes raw text with the simple rule
above. Keep sizes bounded by the input and checked arithmetic everywhere.

Readers of sidecars that the original scans by index (`Metadata/*`, `.rels`
matches, embedded presets, layer ranges/profiles/brim/cut info/custom gcode)
iterate entries in archive order and read by index, so duplicate spellings
follow the original's loop semantics; optional extractor failures are ignored
where the original only logs them. Named reads (root model, relationships,
component parts) use `locate` with literal target text. Model settings and root
model extraction/parse failures still fail model loading (250).
