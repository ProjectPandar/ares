# Saved sliced 3MF export: plate selection

## Upstream boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) passes the CLI selector into the saved-project loader (`src/OrcaSlicer.cpp:1758`). `src/libslic3r/Format/bbs_3mf.cpp:2202–2220` limits object import to the selected plate's members for positive selectors. `OrcaSlicer.cpp:6443–6445,6522–6531` slices every plate for selector `0` and keeps the original plate index for positive selection. `OrcaSlicer.cpp:8081–8082,8133–8136,8385–8405` writes the run report and calls `store_bbs_3mf` with the effective config and selector. `bbs_3mf.cpp:6789–6825,8537–8540,9018–9027` writes checksum, G-code, and metadata using original plate indices.

## Rust boundary

- `crates/ares-cli/src/export_3mf/saved.rs` forwards the saved-project selector instead of treating the action as an alias for `--slice 1`. The export report uses the action selector and completed plate reports; the output is one archive and no loose G-code.
- `crates/ares-core/src/project_slice/cli_plates.rs` owns saved-project slice preparation, prevalidation and ordered plate execution. Add archive capture at that execution boundary so the exporter uses the same applied plate state as the ordinary saved slicing route. Do not reload or recompose each plate in the writer.
- `crates/ares-core/src/project/export/{sliced.rs,xml.rs}` packages the captured plate data through `write_package`. Use the selected import scope for model objects, but retain all saved plate rows in model settings with empty members and no G-code on unselected plates. Use original one-based plate numbers in names, relationships and metadata, including when only plate 2 is exported. Preserve existing shared mesh geometry and saved custom layer events. Replace the saved CLI's one-plate restriction, not the layout validation for ordinary printable instances.

## Acceptance and limits

Run selectors `0`, `1`, and `2` on `tests/parity/custom-gcode-overview/two-plates.3mf` with the pinned Native binary first in both official and seeded lanes. Selector `0` embeds G-code for plates 1 and 2 and reports `plate_index=0`; positive selectors embed only the selected G-code and report that original ID. Verify ordered ZIP members and headers, independent raw checksums, whole per-plate G-code except the generator line, other archive members, whole reports except elapsed fields, and absence of loose G-code. The existing single-plate export and preset refresh/replacement tests remain regression gates.

This slice does not add native-style command-line print options. The `--wall-loops 3` observation belongs to the separate registry intake slice. Multi-plate `--min-save`, cached slices, `--outputdir`, and new interactions with explicit preset replacement or refresh lists are not qualified by these witnesses. No change to the direct STL or secure export API contract.
