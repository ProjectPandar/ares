# `Metadata/plate_N.json` Ignored on CLI Project Load

## Upstream Source Boundary

- `OrcaSlicer/src/slic3r/GUI/PartPlate.cpp:8682-8685` (`PartPlateList::load_from_3mf_structure`):
  - Reads `pattern_bbox_file` (`Metadata/plate_N.json`) only when `m_plater` is non-null (the GUI plater window); CLI loading never constructs a plater, so `Metadata/plate_N.json` is never parsed.
- `OrcaSlicer/src/slic3r/GUI/PartPlate.cpp:5600-5615` (`PartPlate::load_pattern_box_data`):
  - Parses the JSON in a `try`/`catch` and returns `-1` on any failure; the caller ignores the result, so empty, malformed, truncated, `null`, or wrong-typed plate JSON never fails project load, slicing, export, or `--info`.
- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:7045-7055,8571`:
  - Writes `Metadata/plate_%1%.json` during sliced export and preserves pre-sliced blobs for re-slicing; project load does not require it.

## Ares Destination Boundary

- Delete `crates/ares-core/src/project/plate.rs` (`PlateJson`, `PlateObjectBounds`), `ProjectDocuments::plate_documents`, `validate_plate_document`, `JsonRole::Plate`, and the load-time plate JSON parsing/copying in `project/load.rs` and `project/domain/{documents,plate_selection,plater_edits,assembly}`.
- Keep `crates/ares-core/src/project/export/xml/plate.rs` generating `Metadata/plate_N.json` for sliced/arranged exports; the input file is not copied into exported archives.

## Included and Deferred Behavior

- **Included**: CLI loading ignores any existing `Metadata/plate_N.json` (empty, malformed, wrong types, truncated, `null`) with parity for `--slice 0`, `--export-3mf`, and `--info`; exported archives match Native member-for-member.
- **Deferred**: GUI plater `pattern_bbox_file` loading (`PartPlate.cpp:8682-8685`) is outside the CLI/API surface.
