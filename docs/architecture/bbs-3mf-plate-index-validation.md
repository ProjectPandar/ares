# BBS 3MF plate index validation and duplicate handling

When importing a Bambu/Orca 3MF project, `_BBS_3MF_Importer` parses each `<plate>` element's
`plater_id` metadata with C `atoi` (defaulting to `-1` when absent), inserts it into a
`std::map<int, PlateData*>` via `emplace` (so duplicate `plater_id` values keep the first plate and
entries are sorted by ascending ID), and then verifies that every plate ID lies in
`1..=m_plater_data.size()`. Any plate ID `<= 0` or `> count` (including non-contiguous sets such as
`{1, 3}`) fails 3MF loading with `CLI_DATA_FILE_ERROR` (`-6`, exit `250`,
`"Loading of a model file failed."`).

## Source boundary

OrcaSlicer v2.5.0 (`40ecc66f7`). Paths are relative to `src/`.

- `libslic3r/Format/bbs_3mf.hpp:87`: `PlateData()` initializes `plate_index(-1)`.
- `libslic3r/Format/bbs_3mf.cpp:4630-4633` (`_handle_start_config_metadata`):
  `m_curr_plater->plate_index = atoi(value.c_str())`.
- `libslic3r/Format/bbs_3mf.cpp:4969` (`_handle_end_config_plater`):
  `m_plater_data.emplace(m_curr_plater->plate_index, m_curr_plater)` keeps the first `<plate>` for a
  duplicate `plater_id` and orders plates by ascending `plate_index`.
- `libslic3r/Format/bbs_3mf.cpp:1719-1725, 2424-2430`: rejects any map key where
  `it->first <= 0 || static_cast<size_t>(it->first) > m_plater_data.size()` with
  `add_error("invalid plate index"); return false;`.
- `libslic3r/Model.cpp:493-498` and `OrcaSlicer.cpp:1999-2002`: failed `load_bbs_3mf` surfaces as
  `"Loading of a model file failed."` and returns `CLI_DATA_FILE_ERROR` (`-6`, exit `250`).

## Ares destination boundary

- `crates/ares-core/src/project/model_settings.rs`: parse `plater_id` with `atoi`-equivalent
  semantics (defaulting to `-1` when absent) and deduplicate/order `<plate>` entries in
  `ModelSettings::deserialize` using `BTreeMap::entry(id).or_insert(plate)` so both
  `model_settings.plates` and `metadata.plates` keep the first plate on duplicate `plater_id` and
  stay aligned in ascending `1..=N` order.
- `crates/ares-core/src/project/load/metadata.rs`: validate deduplicated plate IDs against
  `1..=count` and return `SliceError::model_read(invalid("invalid plate index"))` when any ID is
  `<= 0` or `> count`, which maps to `CLI_DATA_FILE_ERROR` (`-6`, exit `250`) across `--slice`,
  `--info`, `--export-settings`, and `--export-stl`.

## Included and deferred behavior

- **Included**: `atoi` parsing of `plater_id`, default `-1` when missing, first-wins deduplication
  on duplicate `plater_id`, `1..=count` contiguity validation, and `SliceError::ModelRead` mapping
  for invalid plate indices.
- **Deferred**: No changes to `crates/ares-cli/src/failure/` or per-plate `model_instance`
  resolution beyond keeping the first `<plate>` record.

## Verification

- Dual-lane (`official` and `seeded`) CLI parity tests covering:
  - Non-contiguous plate IDs `{1, 3}` on `--slice 0`, `--info`, `--export-settings`, and
    `--export-stl` (all exit `250` matching Native).
  - Invalid `plater_id="0"` and `plater_id="-1"` on `--slice 0` (exit `250` matching Native).
  - Duplicate `plater_id="1"` with distinct names/objects (first plate wins, exit `0`,
    byte-identical `plate_1.gcode` and `result.json`).
