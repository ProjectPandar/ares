# Direct STL sliced 3MF export

## Upstream boundary

This slice ports the source-format-independent sliced project export owned by
OrcaSlicer v2.5.0:

- `OrcaSlicer/src/OrcaSlicer.cpp:7345` calls
  `PartPlateList::store_to_3mf_structure` after slicing.
- `OrcaSlicer/src/OrcaSlicer.cpp:8061-8081` calls `CLI::export_project`.
- `OrcaSlicer/src/OrcaSlicer.cpp:8369-8405` maps that operation to
  `Slic3r::store_bbs_3mf(StoreParams&)`.
- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:6320-6350` derives export
  strategy flags and delegates to `_save_model_to_file`.
- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:6420-6685` writes the model,
  plate metadata, project settings, and sliced G-code members.

`store_bbs_3mf` receives a placed `Model`; it is independent of whether the
model originated from STL or 3MF input.

## Rust destination

The destination is the existing shared package writer in
`crates/ares-core/src/project/export.rs`, called by
`crates/ares-cli/src/export_3mf.rs`. The existing saved-project exporter is a
temporary compatibility shell around the upstream `store_bbs_3mf` boundary:
it already captures `ProcessedGCode::archive` and emits the shared
`write_package` members, but currently reloads geometry only from a saved 3MF
and rejects direct STL export before slicing.

The direct STL archive facts use the existing
`ProcessedGCode::archive` mechanism for both the single-STL route and the
arranged multi-STL loop. The arranged loop also carries each completed plate's
`SlicedPlate` report and processed G-code so the CLI can publish loose
`plate_<N>.gcode` files and a plate-batch `result.json` for `--outputdir`
(`OrcaSlicer.cpp:7186-7191,8126-8136`); the archive destination is prefixed by
`--outputdir` (`:1372-1381,7365-7378`).

The archive model preserves the placed model instance transform, including any
rotation applied while placing or arranging the STL (`OrcaSlicer.cpp:7345`,
`src/libslic3r/Format/bbs_3mf.cpp:6420-6685`). A sliced direct STL export must
not reconstruct the model instance with an identity rotation.

Loaded machine and process presets compose as one full print configuration:
`OrcaSlicer.cpp:2205` loads each settings JSON without category filtering, and
`update_full_config` (`:3099-3149`) copies every non-metadata key. The process
merge calls (`:3256,3389,3393,3406`) follow the machine merge, so a
printer-category key such as `use_relative_e_distances: "0"` from a process
preset overrides the printer default `true`
(`src/libslic3r/PrintConfig.cpp:8622-8629`). Typed composition therefore keeps
both the printer-typed and process-typed payload of each profile fragment and
overlays the machine contribution before the process contribution. The
relative-extruder `G92 E0` validation (`src/libslic3r/Print.cpp:2726-2800`)
then follows the composed value; validation failure maps to
`CLI_VALIDATE_ERROR` (`-51`, process status `205`) with the report in the
output directory and no archive (`OrcaSlicer.cpp:7009-7034`). A printable-area
failure after slicing maps to `CLI_GCODE_PATH_IN_UNPRINTABLE_AREA` (`-102`,
process status `154`), retains loose `plate_<N>.gcode` and the report, and
exits before archive export (`:7186-7207,8081-8086`).

## Included behavior

- Accept one STL input with loaded machine, process, and filament settings for
  `--slice 1 --export-3mf`.
- Admit CLI print options on direct STL sliced export for single STL
  `--slice 0`/`--slice 1` and arranged multi-STL `--arrange 1 --slice 0`,
  with or without `--outputdir`. The overrides flow through
  `take_cli_config_overrides` and the existing slice request; the archive
  `Metadata/project_settings.config`, embedded G-code and `result.json`
  follow the merged print configuration and its dirty columns
  (`OrcaSlicer.cpp:4158-4221,4254-4256,6423-6425,7340-7371,8061-8081,8126-8136`).
- Accept arranged multi-STL inputs with loaded machine, process, and filament
  settings for `--slice 0 --arrange 1 --export-3mf`, with or without
  `--outputdir`. With an output directory, write each completed plate's loose
  `plate_<N>.gcode` before publishing the archive and write the success report
  from the completed plate reports; without one, keep the archive and report
  in the working directory.
- Slice the already loaded and placed model, capture its plate archive facts,
  and package the same placed model geometry and sliced members through the
  existing shared writer.
- Preserve the strict archive member and G-code comparisons in
  `export_3mf_sliced.rs`.
- Preserve the saved 3MF single-plate export path and its existing validation.

## Deferred behavior

- Explicit plate selection on arranged multi-STL export remains deferred.
- Sliced export shapes outside the direct STL and saved-project single-plate
  paths remain deferred.
- Additional saved-project model features, including painted meshes and
  unsupported archive members, remain deferred as they are for the existing
  exporter.

No independent Ares export pipeline is introduced. The existing geometry and
archive scaffolding is extended only to carry the already loaded model into
the upstream-shaped shared package boundary.
