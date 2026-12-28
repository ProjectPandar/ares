# `Metadata/brim_ear_points.txt` Version & Delimiter Parity

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:3128-3158` (`_BBS_3MF_Importer::_extract_brim_ear_points_from_archive`):
  - `:3129-3134`: checks the optional `brim_points_format_version=` prefix on line 0 and parses the value with `std::stoi(objects[0])`, which throws `std::invalid_argument` / `std::out_of_range` on non-numeric or out-of-range version values and causes 3MF load to fail (`Model::read_from_file` exits `250`).
  - `:3148-3158`: splits each record with `boost::split(..., "|", token_compress_off)` requiring `object_data.size() == 2`, then splits `object_data[0]` with `boost::split(..., "=", token_compress_off)` requiring `object_data_id.size() == 2`. Records containing extra `|` or `=` delimiters are logged and skipped.
  - `:3169-3177`: only `version == 0` parses point tuples; non-empty parsed vectors are inserted only when `object_id` is non-zero and not already present.

## Ares Destination Boundary

- `crates/ares-core/src/project/brim_ear_points.rs` (`load`, `import_text`, `import_record`):
  - Parse `brim_points_format_version=` with strict `std::stoi`-compatible integer parsing (leading ASCII whitespace, optional `+/-`, contiguous ASCII decimal digits within `i32` range), returning `Err(SliceError::InvalidInput(...))` on invalid or out-of-range values so 3MF import rejects them with exit code `250`.
  - Enforce exact two-part splits on `|` and `=` (skipping records with extra `|` or `=`), instead of `split_once`.

## Included & Deferred / Excluded Behavior

- **Included**: Non-numeric / overflowing `brim_points_format_version=` header rejection (`rc=250`), exact two-part `|` and `=` record validation, CRLF (`0\r`) compatibility, valid `version=0` and non-zero version handling, and duplicate `object_id` handling.
- **Excluded (Upstream UB)**: `bbs_3mf.cpp:3166-3173` indexes `object_data_points[i + 0..3]` without checking `i + 3 < object_data_points.size()`, causing an out-of-bounds `SIGSEGV` (`rc=-11`) in Native OrcaSlicer on empty values (`object_id=1|`) or extra spaces (`object_id=1|  0   -5  -5   4  `). Ares intentionally preserves bounds-safe tuple parsing rather than reproducing upstream memory corruption.

## Verification

Dual-lane (`official` + `seeded`) parity tests against Native OrcaSlicer v2.5.0 verifying:
1. Extra `|` delimiter record skipped (full G-code parity, no brim emitted).
2. Extra `=` delimiter record skipped (full G-code parity, no brim emitted).
3. Non-numeric `brim_points_format_version=abc` rejected by both Native and Ares CLI with exit code `250`.
4. Valid CRLF header (`brim_points_format_version=0\r\n`) continues to match Native byte-for-byte.
