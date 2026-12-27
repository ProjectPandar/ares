# Multi-Plate Directory Output and Relative Filename Formats

## Upstream Boundary

- `OrcaSlicer/src/OrcaSlicer.cpp:7180-7195,7280-7285`:
  Each sliced plate computes `outfile = outfile_dir + "/plate_" + std::to_string(index + 1) + ".gcode"` and passes it to `print_fff->export_gcode(outfile, ...)`, logging `found slicing or export error for partplate <N>` and recording exit `-100` on standard exceptions.
- `OrcaSlicer/src/libslic3r/Print.cpp:3982-3986` (`Print::export_gcode`) and `OrcaSlicer/src/libslic3r/PrintBase.cpp:78-119` (`PrintBase::output_filename`, `PrintBase::output_filepath`):
  When the plate path is an existing directory (`boost::filesystem::is_directory(p)`), `output_filepath` resolves `p / this->output_filename(filename_base)` where `output_filename` renders `filename_format` and appends `.gcode` whenever `filename.extension().empty()` (including extensionless names and trailing-slash directory prefixes such as `sub/` -> `sub/.gcode`).
- `OrcaSlicer/src/libslic3r/GCode.cpp:2901-2915` (`GCode::do_export`):
  After resolving the final path, `do_export` checks `folder = file_path.parent_path()` and creates a single missing directory level via `fs::create_directory(folder)` (emitting the Boost `create_directory` error when a grandparent directory is absent).

## Rust Destination Boundary

- `crates/ares-cli/src/slice_plates.rs` (`run`):
  - Register `context.with_gcode_filename(input_file, output_name)` whenever `directory` contains any `plate_*.gcode` directory so `--slice 0` renders `filename_format` per plate even when `plate_1.gcode` is not a directory.
  - Clear `output_name` per plate in `make_sink`, pass `output_name` to `gcode_file_sink::open_plate` when that plate's target path is a directory (`path.is_dir()`), and route `sink_error` through `CliPlateFailureKind::Slice` (`gcode_file_sink::export_error`) so multi-plate export failures emit the same diagnostic log, stderr, and `result.json` as single-plate runs.
- `crates/ares-cli/src/gcode_file_sink.rs` (`open_plate`):
  - Remove the temporary single-component filename restriction documented as deferred in `docs/architecture/cli-loose-gcode-failure.md`, join the rendered path onto `target` matching `PrintBase::output_filepath`, and append `.gcode` when the rendered path has no extension (including trailing `/` or `\`), letting the existing single-level `prepare_parent` handle one-level subdirectory creation and missing-grandparent Boost diagnostics.

## Included vs Deferred Behavior

- **Included:**
  - Multi-plate `--slice 0` directory resolution when all or only a subset of `plate_N.gcode` entries are directories, including malformed `filename_format` failure on a later plate directory.
  - Relative subdirectory `filename_format` templates (e.g. `sub_{layer_height}/out.gcode`, `sub_{layer_height}/out`, `sub/`, `dir_p{plate_number}/out.gcode`) and missing-grandparent error parity (`a/b/out.gcode`).
- **Deferred:**
  - `{user}` host-environment placeholder (already deferred in `docs/architecture/cli-loose-gcode-failure.md`).
  - Buffered replacement-preset directory resolution and `--export-statistics` sidecar naming when `plate_N.gcode` is a directory.
