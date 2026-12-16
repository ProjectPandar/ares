# Plain slice: invalid plate selection diagnostics

## Upstream boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) declares the
signed `--slice` selector (`src/libslic3r/PrintConfig.cpp:12780-12785`), whose
values are `0-all plates, i-plate i, others-invalid`. `CLI::run` copies the
selector into `plate_to_slice` when reading the config
(`src/OrcaSlicer.cpp:1544,1573-1575`). For inputs that are not Bambu-family
3MF projects, a positive selector is reset to 0 after model loading with a
warning (`:2042-2046`); negative selectors are not reset.

The part-plate list starts with one plate (`PartPlateList::init`,
`src/slic3r/GUI/PartPlate.cpp:5979-6007`). Saved projects replace that list
from the archive's plate structure (`src/OrcaSlicer.cpp:4699-4714`); direct
STL inputs keep the single initial plate before arrangement. Presets and
their vendor diagnostics are resolved before the selector is checked, so a
saved project with an unresolved embedded preset logs
`find_preset_vendor Could not find vendor for preset <name>` first.

The signed selector is validated against the loaded plate list before the
action loop (`src/OrcaSlicer.cpp:5291-5296`):

- `plate_to_slice < 0 || plate_to_slice > partplate_list.get_plate_count()`
  is rejected.
- `:5293` emits an error record `invalid plate id <selection>, total <count>`.
- `:5294` calls
  `record_exit_reson(outfile_dir, CLI_INVALID_PARAMS, 0, cli_errors[CLI_INVALID_PARAMS], sliced_info)`.
- `:5295` calls `flush_and_exit(CLI_INVALID_PARAMS)`.

`CLI_INVALID_PARAMS` is `-2` (`src/libslic3r/Utils.hpp:44`) and its message is
`"Invalid parameters to the slicer."` (`src/OrcaSlicer.cpp:193-196`). The
Linux `flush_and_exit` macro (`:486-495`) prints
`run found error, return -2, exit...\n` on stdout and returns -2, which
becomes process status 254. `record_exit_reson` (`:535-586`) writes
`result.json` to `outputdir` when nonempty, otherwise to the working
directory, with `plate_index: 0`, `return_code: -2`, the invalid-parameters
`error_string`, zero timing and slicing fields, `warnings: []`,
`strict_mode`, and no `sliced_plates` entries. It writes no G-code.

CLI logging is configured from `--debug` and `--logfile` before model loading
(`src/OrcaSlicer.cpp:1524-1535`); `utils.cpp:160-200` admits error records at
nonzero levels and suppresses them at level 0. The default sink is
`00000.log` in the working directory, while `--logfile` redirects the same
records. The vendor warning format and threshold are documented in
`docs/architecture/cli-project-vendor-log.md`.

## Rust boundary and scope

`crates/ares-cli/src/direct_project.rs` validates a saved project's signed
selector at `:164-173`, before `presets::load` and the `ProjectPresets::Saved`
branch that calls `DiagnosticLog::project_vendors` (`:257-262`). On an
`InvalidPlateSelection` error, load the saved presets, emit their project
vendor diagnostics before recording the invalid-plate error, and preserve the
saved project's `upward_compatible_machine` report in the failure result. The
helper `DiagnosticLog::invalid_plate_selection`
(`crates/ares-cli/src/diagnostics.rs:95-98`) already uses the configured error
threshold and log destination. Valid selectors retain their existing route,
and failure mapping keeps exit 254, stdout, empty stderr, and `result.json`.

`crates/ares-cli/src/direct_stl.rs` calls
`inputs::slice_selection` (`:94`) before loading model files. In
`crates/ares-cli/src/direct_stl/inputs.rs`, a negative selector for all-STL
inputs returns `CliFailure::invalid_slice_selection` along with the signed
selector. `direct_stl.rs` releases the filament-id borrow, emits
`invalid plate id <selection>, total 1` through `args.diagnostics` using the
single initial plate count, and returns that failure.

Included: saved 3MF positional `--slice N --outputdir OUT saved.3mf` with
embedded presets and a signed selector outside `0..=plate count`, on
one-plate and two-plate projects; direct STL positional `--slice -1` with
explicit presets; default logging, `--debug 0`, and `--logfile`.

Excluded from this slice: saved-project preset replacement combinations
(`--load-settings` / `--load-filaments`) on an invalid selector, plain 3MF
direct inputs, positive selectors on non-Bambu inputs (`--export-3mf` routes
are covered separately), and non-Linux builds.

## Acceptance

Use Native-resaved one-plate and two-plate saved projects, running pinned
Native first in both official and seeded environments before Ares. For each
invalid signed selector, require exit 254, stdout
`run found error, return -2, exit...\n`, empty stderr, an elapsed-normalized
`result.json` equal to Native with `return_code: -2`, `plate_index: 0`, and
`error_string: "Invalid parameters to the slicer."`, no G-code, equal output
inventories, and equal log bytes.

Cases: one-plate `--slice 2` and `--slice -1`; two-plate `--slice 3` and
`--slice -1`, including the preceding
`find_preset_vendor Could not find vendor for preset Creality Generic PLA`
record; `--debug 0` creating no log; `--logfile diag.log` receiving only the
invalid-plate record; and direct STL `--slice -1` with explicit presets
recording `invalid plate id -1, total 1`. Valid saved and direct-STL slice
selectors remain regression checks.
