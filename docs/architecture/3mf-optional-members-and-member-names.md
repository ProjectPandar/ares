# Optional 3MF members, member names and miniz extraction details

OrcaSlicer 2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) loads 3MF
members through miniz. The first Ares port in `3mf-miniz-package-reader.md`
covered container acceptance, but several callers still treated optional or
renamed members as required or read them by raw archive name.

## Original behaviour

- `mz_zip_reader_extract_to_mem_no_alloc` and `_to_callback` return success
  with no bytes for a directory member or a zero compressed size
  (`deps_src/miniz/miniz.c:4407-4408`, `:4623-4624`). `_to_file` rejects a
  directory before opening the output (`:5127-5128`), while stored/deflate
  extraction writes the complete payload to the file callback before the CRC
  check fails (`:4605-4800`, `:5118-5149`). The temporary file remains when
  only the CRC is wrong; it is absent for encryption, unknown methods, zero
  size or a directory member.
- XML and text extractors size their buffers from `stat.m_uncomp_size`
  (`bbs_3mf.cpp:2601-2642`, `:2993-3135`, `:3417-3495`, `:3502-3555`), so a
  non-empty member with the directory attribute leaves a zero-filled buffer
  of that declared size. Required XML parsing therefore fails (model settings
  XML or the sidecar property-tree parsers), while an actually empty file is
  skipped by the `> 0` guards. `model_settings.config` extraction/XML failure
  is fatal only for BBL-family packages (`:2085-2093`); non-BBL packages log
  and continue. `filament_sequence.json` and project settings extraction
  failures are always non-fatal (`:2806-2810`, `:3502-3514`).
- The archive's main loop normalises `\` to `/` in the `file_stat` name and
  matches every entry in archive order; it never strips `./` or a leading
  `/`. All metadata readers must therefore use that same central-directory
  member list rather than `locate_file` with a canonical string. Entries
  reached through the list are read by index so a stored backslash spelling is
  still found. The list still skips `..` traversal names.
- Sub-model `.model` members use `ObjectImporter::extract_object_model`
  (`bbs_3mf.cpp:6103-6138`): a directory member with non-zero declared size
  passes its size check, miniz returns empty success without invoking the XML
  callback, and the importer accepts an empty object list. The root model
  stays required and fails model loading. The root relationships and
  component/model targets keep literal `locate_file` lookup.
- `Metadata/plate_<N>.json` is not parsed by the original main loop; Ares
  reads it only as optional sliced-plate metadata and skips unreadable,
  empty, directory or malformed documents. Preview PNGs and
  `Auxiliaries/` members are extracted to the backup directory: missing files
  (encrypted, unknown method, empty, directory) are omitted on export, while
  a wrong-CRC stored/deflate member still contributes its bytes. Auxiliary
  extraction also needs the raw name to contain the literal `Auxiliaries/`
  prefix (`:2936-2940`); a backslash spelling is accepted by the main loop but
  produces no exported auxiliary member.
- Miniz's central-directory stored-size and zero-compressed checks apply only
  when both 32-bit sizes are not `0xFFFFFFFF` (`miniz.c:3769-3773`), and the
  ZIP64 extra scan stops at the first ZIP64 field (`:3730-3763`).
- `_BBS_3MF_Importer::_extract_model_from_file` extracts ZIP member bytes with
  the `zip` crate's zlib-rs decoder before this port; `miniz_oxide` decode cost
  must be measured on a large project and may only replace it when total
  instructions stay within +1%.

## Design

- `ProjectArchive` exposes the declared uncompressed size, directory flag and
  indexed read together with one normalised member list. `matching_entries`
  keeps directory entries and skips only `..` traversal names;
  `entry_index`/`read_index`-based lookups serve every list-discovered caller
  (`load.rs`, `load/io.rs`, `export/geometry/load.rs`, `upward_machine.rs`,
  `cli_config.rs`, `saved_presets.rs`, `saved.rs`, `saved_assets.rs`,
  `sliced.rs`). Relationship and root-model lookups stay literal.
- `read_optional` tries matching entries in order and ignores extraction
  failures. Plate JSON parsing skips any unreadable/malformed document.
  Cut-information and layer-range readers skip only declared-zero members;
  non-zero directory members reach the parser and fail like the original.
  Non-BBL `model_settings` load failures are ignored; BBL failures remain
  model-load errors.
- Sub-model loads synthesise an empty `ModelDocument` when an indexed member
  is a directory with non-zero declared size; other sub-model parse failures
  remain fatal. Root model directory members still fail.
- Export image/auxiliary loads read the member bytes ignoring only a CRC
  mismatch, keep non-empty bytes for copying, and drop members whose extraction
  cannot produce a file. Saved auxiliary output additionally requires the raw
  `Auxiliaries/` prefix used by the original temporary-file extractor.
- `PackagePath` constructors are infallible and `resolve` is removed in favour
  of `entry`. The central-directory checks match miniz's `0xFFFFFFFF` guard
  verbatim, and the unused ZIP64 tracking variable is deleted. The deflate
  decoder is kept only if instruction measurement on a 15 MB project stays
  within the +1% budget; otherwise the zip crate's zlib-rs decoder is used for
  the payload.
