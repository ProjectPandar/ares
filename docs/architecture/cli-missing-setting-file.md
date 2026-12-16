# CLI missing setting file report

## Upstream behavior

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) reads every
`--load-settings`, `--load-filaments` and `--uptodate-settings` file through the
`load_config_file` lambda in `CLI::run` (`src/OrcaSlicer.cpp:2204-2276`). Its
first step is an existence check (`:2206-2209`):

```cpp
if (! boost::filesystem::exists(file)) {
    boost::nowide::cerr << __FUNCTION__<< ": can not find setting file: " << file << std::endl;
    return CLI_FILE_NOTFOUND;
}
```

`__FUNCTION__` inside the lambda is `operator()`, and `file` is the argument as
given. Every caller records and exits on a non-zero return:
`--load-settings` at `:2283-2287`, `--load-filaments` at `:2424-2428`, and
`--uptodate-settings` at `:2545-2549`. The exit is `CLI_FILE_NOTFOUND` (-3,
`src/libslic3r/Utils.hpp:45`), so:

* stdout is `run found error, return -3, exit...`;
* the exit status is 253;
* `result.json` holds `return_code` -3, `error_string`
  `The input files to the slicer are not found.` (`:197`) and `plate_index` 0;
* nothing is written to the diagnostic log.

These loops run after the input models are loaded (`:1700-2050`) and before the
upward-compatible report is committed (`:3005`), so the report carries no
`upward_compatible_machine`.

## Ares boundary

`crates/ares-cli/src/preset_sources.rs::read_preset_files` reads the listed
files for three Native-argv slice routes:

* `direct_project/replacement.rs::slice`, a 3MF with `--slice <n>`;
* `slice_plates.rs::run`, a 3MF with `--slice 0`;
* `direct_stl.rs`, an STL with loaded presets.

It maps every read error to a plain I/O error, so a missing file exits 1 with
`Error: Loading setting file "<file>" failed: No such file or directory (os error 2)`
and writes no `result.json`.

The `--export-3mf` and `--export-settings` reader, `read` in
`preset_sources/export.rs`, already produces the upstream record: it maps
`NotFound` to the -3 family failure with stderr
`operator(): can not find setting file: <file>` and other read errors to the -5
`CliFailure::invalid_preset_file`.

## Change

* Rename that reader to `read_setting_files`, make it crate-visible and
  re-export it from `preset_sources`.
* The three slice routes call it with the report location they already use for
  their other family failures (`output` in the 3MF and STL routes,
  `result_path` in `slice_plates`).

`read_preset_files` keeps its mapping for the Ares-only readers
(`--project-preset-catalog`, the `slice` subcommand assembly and hub routes).
`slice_plates::run` also serves `ares slice --plate`, which therefore takes the
same record.

## Verification

The parity test is `crates/ares-cli/tests/orca_parity/cli_missing_setting_file.rs`,
a child of `cli_exit_channels.rs`. Each case runs Native and Ares with the same
argv in a working directory whose `out/` already exists. It requires exit 253 and
the -3 stdout and stderr from Native, then compares Ares's exit status, stdout and
stderr, the working-directory inventory and the complete `result.json`
(`result_comparison_bytes`). Cases:

* the tracked X1C stock project with a missing `--load-filaments` file, and with
  a missing `--load-settings` file (relative names);
* the tracked MK4 stock project with a missing `--load-filaments` file;
* a missing `--load-settings` file given as an absolute path;
* a missing second filament slot after a real filament JSON;
* a missing settings file followed by a malformed filament file, where the
  missing file is reported first;
* an STL with a real machine JSON and a missing process file;
* the X1C project with `--slice 0` and a missing `--load-filaments` file.

The test runs in both the official and seeded lanes.

## Deferred

* Native checks each file for existence and parses it before moving to the
  next file, while Ares reads every listed file before parsing any. So when an
  earlier file is malformed or of the wrong kind and a later file is missing,
  Native reports the earlier file (-5) and Ares reports the missing one (-3). The
  malformed-file record itself (exit 251, `result.json` -5, and the
  `load_from_json: parse … got a nlohmann::detail::parse_error` log lines) and
  this order are tracked as TODO 200.
* Other read errors on the slice routes now take the reader's -5 mapping. Its
  log records belong to the same TODO 200 boundary.
* `--uptodate-settings` (`native_refresh.rs`, `:2545-2549`) and
  `--inspect-mesh` (`mesh_inspect.rs`) still read through `read_preset_files`.
  The refresh reader has no report location outside Linux.
