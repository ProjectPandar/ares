# Damaged Project Sidecars Keep Partial Reads

## Upstream Boundary

- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:1698-1703,2106-2113`: `Metadata/slice_info.config` is parsed through `_extract_xml_from_archive` with `m_parsing_slice_info = true`; Expat calls element handlers as it parses and a truncated document keeps the elements handled before the syntax error (`:2601-2650`, `add_error` only).
- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:3500-3556`: `_extract_filament_sequence_from_archive` parses `Metadata/filament_sequence.json` inside one `try` block while iterating plates in ascending plate-ID order; a malformed or type-invalid entry on a later plate stops that loop and keeps all plates handled before the throwing entry.

## Rust Destination

- `crates/ares-core/src/project/filament_sequence.rs`: existing `FilamentSequences::read` already returns default for empty/parse-failing JSON and keeps earlier plates before a break; extend verification to a two-plate partial read.
- `crates/ares-core/src/project/slice_info.rs`: add a tolerant streaming `parse` that collects `<header_item key value>` entries until an XML syntax/read error, then returns the collected header instead of failing the project load or discarding the sidecar.
- `crates/ares-core/src/project/load.rs` and `crates/ares-core/src/project/load/archive.rs`: use the tolerant slice-info parse for both full and CLI geometry loads.

## Included Behavior

- A truncated `Metadata/slice_info.config` (cut in the middle of a later plate) still loads and all CLI routes match Native.
- A two-plate `Metadata/filament_sequence.json` with a valid first plate and a type-invalid second plate keeps the first plate's sequence and matches Native slicing output.

## Deferred Behavior

- Upstream's internal importer diagnostic log lines are not emitted to CLI stdout/stderr.
