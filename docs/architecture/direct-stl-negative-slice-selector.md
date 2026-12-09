# Negative slice selectors for direct STL

## Upstream behavior

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) reads `--slice` as a signed `ConfigOptionInt` (`src/OrcaSlicer.cpp:1573–1575`). The non-Bambu import reset applies only to positive values (`:2042–2045`), so a negative value reaches the plate-ID check (`:5291–5295`). That check calls `record_exit_reson` with plate index `0` and then `flush_and_exit(CLI_INVALID_PARAMS)` (`:487–494`). `CLI_INVALID_PARAMS` is `-2` (`src/libslic3r/Utils.hpp:44`), observed as process exit status `254` on Linux. Its report message is `Invalid parameters to the slicer.` (`src/OrcaSlicer.cpp:196`).

The Linux report writer (`src/OrcaSlicer.cpp:535–585`) writes `result.json` in the output directory. This rejection occurs before plate slicing: it writes no G-code, reports no completed plates, and leaves slice settings at their initial values. A negative selector is not all-plates mode.

Native declares `prepare_time` and `export_time` without initializers (`src/OrcaSlicer.cpp:258–259`). The writer reads both at `:555–556`, but the rejection exits before their first assignments (`:6294`, `:8127`). Reading these uninitialized values is undefined behavior. Ares writes zero for both timings instead.

## Ares boundary and scope

`crates/ares-cli/src/args.rs:78–84` already parses a signed selector. `crates/ares-cli/src/direct_stl.rs::run` consumes it at the `u32::try_from` conversion (`:95–100`), after dispatching saved 3MF input to its own route (`:73–86`). For a negative selector on the direct STL route, replace the generic I/O error with the existing `CliFailure::invalid_slice_selection` (`crates/ares-cli/src/failure/report.rs:232–242`). Use the existing output path so that the Linux failure report is written beside the prospective `plate_1.gcode`. Keep argument parsing, zero and positive selectors, and plate publication unchanged.

This covers negative selectors on the direct STL route only. Defer 3MF routes, selectors greater than the plate count, and slice-time failure publication order. The witness uses one valid STL with loaded stock presets and an explicit existing output directory; it does not establish error precedence against missing or invalid inputs or behavior for other model formats.

## Parity checks

Run a valid synthetic single-STL case with `--slice -1` against the official and seeded Native CLIs. Check exit status `254` and require the output directory to contain only `result.json`, with no G-code. Compare every parsed report field with Native in each lane except `prepare_time` and `export_time`, and assert that Ares writes zero for both. Run the direct-STL `--slice 0` and `--slice 1` controls in both lanes: both must succeed, report plate index `0` and `1` respectively, and publish `plate_1.gcode` with the existing successful-slice parity checks.
