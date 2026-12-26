# Non-fatal malformed `Metadata/filament_sequence.json` handling

During BBS 3MF import, `_BBS_3MF_Importer::_extract_filament_sequence_from_archive` is a `void`
helper that catches JSON parse and element-type exceptions non-fatally: an empty, syntactically
malformed, or type-invalid `Metadata/filament_sequence.json` records a non-fatal importer diagnostic
and does not abort 3MF loading or slicing.

## Source boundary

OrcaSlicer v2.5.0 (`40ecc66f7`). Paths are relative to `src/libslic3r/`.

- `Format/bbs_3mf.cpp:3500-3555` (`_BBS_3MF_Importer::_extract_filament_sequence_from_archive`):
  - Returns early without failing the import if `stat.m_uncomp_size == 0` (`:3502-3505`).
  - Wraps `nlohmann::json::parse(buffer)` and the ascending `m_plater_data` plate iteration
    (`filament_sequence`/`sequence`, `nozzle_sequence`, optional `optimal_assignment`) in
    `try { ... } catch (const std::exception& e) { add_error(...); }` (`:3514-3554`).
  - Mutates each plate in ascending plate-ID order inside the `try` block, so an exception on a
    later plate stops the loop while retaining any earlier valid plates, and a top-level parse
    error leaves all plate sequences empty.

## Ares destination boundary

- `crates/ares-core/src/project/filament_sequence.rs`: update `FilamentSequences::read` so empty
  input or a top-level JSON parse error returns `Ok(Self::default())`, and an element-type
  deserialization error inside the ascending `plate_ids` loop breaks out and returns the sequences
  parsed up to that point (`Ok(Self(sequences))`). Call sites (`project/load.rs` and
  `project/load/archive.rs`) require no signature or control-flow changes.

## Included and deferred behavior

- **Included**: Non-fatal recovery for empty `Metadata/filament_sequence.json`, malformed JSON
  syntax, and invalid array element types during plate iteration.
- **Deferred**: Non-fatal importer warning log text (not emitted to CLI stdout/stderr or
  `result.json`).

## Verification

- Dual-lane (`official` and `seeded`) CLI parity test slicing a BBS 3MF containing malformed JSON
  (`{not valid json`), an empty `Metadata/filament_sequence.json`, and an invalid non-integer
  element in `filament_sequence`, verifying exit `0` and byte-identical `plate_1.gcode` and
  `result.json`.
