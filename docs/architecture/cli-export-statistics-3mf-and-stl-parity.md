# CLI `--export-statistics` Parity on `--export-3mf` and `--export-stl`

## Upstream Source Boundary

- `OrcaSlicer/src/OrcaSlicer.cpp:1621-1622`: parses `--export-statistics` (`ConfigOptionBool`) once for the CLI invocation.
- `OrcaSlicer/src/OrcaSlicer.cpp:7208-7218`: after each sliced plate writes its G-code when `!outfile_dir.empty()`, exports `plate_N.statistics.json` beside the G-code file; write failures report `CLI_EXPORT_STATISTICS_ERROR` (`-25`, `"Failed exporting the G-code statistics."`).
- `OrcaSlicer/src/OrcaSlicer.cpp:7345`: passes `export_statistics` into `PartPlateList::store_to_3mf_structure(..., export_statistics)` so each sliced plate's statistics JSON is also stored on `PlateData::statistics`.
- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.hpp:37,106-107` and `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:9066-9074`: writes `Metadata/plate_%1%.statistics.json` inside the exported 3MF archive immediately after `Metadata/plate_%1%.gcode` entries and before `Metadata/_rels/model_settings.config.rels`.
- `OrcaSlicer/src/OrcaSlicer.cpp:6284-6332`: non-slicing actions such as `--export-stl` do not reject `--export-statistics`; the flag is a no-op when no plate is sliced.

## Rust Destination Boundary

- `crates/ares-core/src/slicer_context.rs`: carry `export_statistics: bool` on `SlicerContext` (`with_export_statistics`) so sliced-export core paths record moves and serialize plate statistics JSON when requested.
- `crates/ares-core/src/project/export.rs`, `crates/ares-core/src/project/export/saved_assets.rs`, `crates/ares-core/src/project/export/sliced.rs`, `crates/ares-core/src/project/export/sliced/selection.rs`, `crates/ares-core/src/project/export/sliced/member.rs`, `crates/ares-core/src/project/export/sliced/package.rs`, `crates/ares-core/src/project/export/arranged.rs`: attach optional `statistics: Option<Vec<u8>>` to `SlicedMembers`, emit `Metadata/plate_N.statistics.json` immediately after `Metadata/plate_N.gcode` in `write_package`, and surface plate statistics JSON alongside G-code during `export_with_report` so the CLI can write loose sidecars.
- `crates/ares-cli/src/export_3mf.rs`, `crates/ares-cli/src/export_3mf/options.rs`, `crates/ares-cli/src/export_3mf/archive.rs`, `crates/ares-cli/src/export_3mf/saved.rs`, `crates/ares-cli/src/export_3mf/stl.rs`, `crates/ares-cli/src/export_3mf/plain.rs`: remove the `sliced && args.export_statistics` refusal, enable move recording and statistics embedding when `args.export_statistics` is set, and write loose `plate_N.statistics.json` sidecars in `--outputdir` matching `OrcaSlicer.cpp:7208-7218`.
- `crates/ares-cli/src/export_stl/routes.rs`: remove `--export-statistics` from `reject_unsupported` so `--export-statistics --export-stl` matches Native.

## Included vs Deferred Behavior

- **Included**:
  - `--export-statistics` with `--slice <0|N> --export-3mf <FILE>` across saved single-plate 3MF, saved multi-plate 3MF, plain 3MF, single STL, and multi-STL arranged plates: writes loose `plate_N.statistics.json` sidecars when `--outputdir` is set AND embeds `Metadata/plate_N.statistics.json` inside the exported 3MF archive in upstream member order.
  - `--export-statistics` with `--export-stl`: admitted as a no-op with exit `0`, matching Native.
  - Sidecar write failure under `--slice ... --export-3mf --export-statistics`: reports `CLI_EXPORT_STATISTICS_ERROR` (`-25`), matching Native.
- **Deferred**:
  - SLA slicing statistics paths (`OrcaSlicer.cpp:7224`, SLA is out of scope).
  - Non-FFF statistics formats or GUI-only `Plater` statistics views.

## Temporary Compatibility Shell Replacement

Replaces the temporary CLI refusals in `crates/ares-cli/src/export_3mf.rs` (`unsupported_option("--export-statistics")`) and `crates/ares-cli/src/export_stl/routes.rs` (`reject_unsupported`) with the upstream `OrcaSlicer.cpp` + `bbs_3mf.cpp` behavior.
