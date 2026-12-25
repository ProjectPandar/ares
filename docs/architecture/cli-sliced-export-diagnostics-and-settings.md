# CLI Sliced Export Diagnostics, Plate Maps, Load Errors, and Settings Completion

Source-cited Rust rewrite slice of `OrcaSlicer/src/OrcaSlicer.cpp`, `OrcaSlicer/src/libslic3r/GCode.cpp`, `OrcaSlicer/src/libslic3r/PrintConfig.cpp`, and `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp` (upstream OrcaSlicer `v2.5.0-beta`).

## Included Upstream Behavior and Rust Destination Boundaries

1. **Mid-export output directory creation and error report (`GCode.cpp:2905-2910`, `GCode.cpp:8297`, `OrcaSlicer.cpp:7276-7284`)**
   - `GCode::do_export` creates the missing parent folder of `--outputdir` and logs `[WARNING]: the parent path <dir> is not there, create it!` before evaluating custom G-code templates or checking the flush-volumes matrix size; when a mid-export exception fails with `CLI_SLICING_ERROR` (`-100`, exit `156`), `record_exit_reson` writes `result.json` inside that folder.
   - **Destination**: `crates/ares-cli/src/diagnostics.rs`, `crates/ares-cli/src/export_3mf/saved.rs`, `crates/ares-cli/src/export_3mf/saved/plates.rs`.

2. **Missing `--export-3mf` failure log lines (`OrcaSlicer.cpp:6763,6885,7049`)**
   - Unmappable filaments on multi-extruder printers (`CLI_FILAMENT_CAN_NOT_MAP`, `-66`, exit `190`) log `plate <n> : some filaments can not be mapped under auto mode for multi extruder printer ` (`:6763`) or `... under manual mode ...` (`:6885`).
   - An empty print after `Print::apply` (`CLI_NO_SUITABLE_OBJECTS`, `-50`, exit `206`) logs `plate <n>: Nothing to be sliced, Either the print is empty or no object is fully inside the print volume after apply.` (`:7049`).
   - **Destination**: `crates/ares-core/src/slice_error.rs`, `crates/ares-core/src/project_slice/state/manual_filament.rs`, `crates/ares-cli/src/diagnostics.rs`, `crates/ares-cli/src/export_3mf/saved.rs`.

3. **Manual multi-extruder `filament_maps` preservation on sliced 3MF export (`OrcaSlicer.cpp:6785-6867,7120-7130`, `bbs_3mf.cpp:8512-8534`)**
   - On multi-extruder printers in `Manual` / `NozzleManual` mode without a CLI `--filament-map` override, `PartPlate` keeps its saved `filament_maps` metadata instead of overwriting it with the single-nozzle fallback `[1]`.
   - **Destination**: `crates/ares-core/src/project/export/sliced/plate_maps.rs`.

4. **Malformed `custom_gcodes_per_print_z.xml` exit code and stderr (`bbs_3mf.cpp:3445`, `OrcaSlicer.cpp:1930-1980`)**
   - A missing required XML attribute in `Metadata/custom_gcodes_per_print_z.xml` (`No such node (<xmlattr>.<key>)`) fails project load with `CLI_LOAD_PROJECT_FAILED` (`-6`, exit `250`) and `<path>: No such node (<xmlattr>.<key>)` on stderr rather than a generic exit-1 error.
   - **Destination**: `crates/ares-cli/src/first_3mf.rs`, `crates/ares-cli/src/failure/export.rs`, `crates/ares-cli/src/failure/report.rs`.

5. **Variant-default completion before saved sliced 3MF settings export (`OrcaSlicer.cpp:4250-4259`, `PrintConfig.cpp:11402-11430`)**
   - Before serializing `Metadata/project_settings.config` in a sliced 3MF archive, missing `FullPrintConfig` defaults for `filament_options_with_variant` keys are materialized before `normalize_filament_values_to_variants` expands them to `filament_self_index.size()`.
   - **Destination**: `crates/ares-core/src/project_slice/gcode_emit/archive.rs`.

## Deferred Adjacent Behavior

- Deferred saved-3MF export refusals (`painted saved mesh`, multi-part/non-translation `saved model metadata or transforms`, `additional saved archive members`), Qhull precision warnings on degenerate meshes, and unsliced empty `00000.log` creation stay outside this slice.
- Existing Ares CLI failure and archive export scaffolding remains a temporary compatibility shell where adjacent upstream paths are not yet ported.
