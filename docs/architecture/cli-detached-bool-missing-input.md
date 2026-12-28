# Detached token after bare boolean print flag

## Scope

When a bare boolean or boolean-vector print option (such as `--enable-support 1`
or `--enable-pressure-advance false`) leaves the following non-flag token in
positional inputs, let direct CLI actions reach input-existence checking so
missing positional paths exit with `CLI_FILE_NOTFOUND` (`253`,
`No such file: <path>`) and print no orientation table, instead of aborting at
CLI parse time with exit code `2`.

## Upstream contract (v2.5.0)

- `PrintConfig.cpp:7316` defines `enable_support` as `coBool`;
  `PrintConfig.cpp:12857` defines `enable_pressure_advance` as `coBools`.
- `Config.cpp:1848-1855, 1900-1905` (`DynamicConfig::read_cli`): when
  `optdef.type == coBool || optdef.type == coBools` and no `=` is attached, the
  flag does not consume the following argument and instead sets the option to
  true.
- `Config.cpp:1796-1799`: the following non-flag token (such as `"1"` or
  `"false"`) is appended to `m_input_files`.
- `OrcaSlicer.cpp:8206, 8216-8217`: `CLI::setup` resolves each entry of
  `m_input_files` against the invocation working directory.
- `OrcaSlicer.cpp:1724-1729`: `CLI::run` checks `boost::filesystem::exists(file)`
  for each entry of `m_input_files` in order before loading models or running
  orientation (`OrcaSlicer.cpp:5270`), printing `No such file: <file>` to
  stderr, writing `result.json`, and exiting `CLI_FILE_NOTFOUND` (`-3` / `253`).

## Ares destination

- `crates/ares-cli/src/args/print_options.rs`: admit direct CLI actions in
  `resolve` when any positional input does not exist (`missing_input_route`), so
  `first_3mf::admit_direct` reports `CliFailure::missing_input` (`253`) instead
  of rejecting the non-`.stl` positional token at parse time.

## Deferred

- Broadening `print_options` route admission for unsupported multi-format
  combinations where all non-STL/non-3MF positional files exist on disk.

## Verification

Native-backed parity tests in both lanes verify exit status (`253`), stdout
(including no orientation table when `--orient 1` is passed), normalized stderr
(`No such file: <CWD>/<token>`), `out/` inventory, and `out/result.json` for
`--enable-support 1` before an existing STL and `--enable-pressure-advance false`
before a missing STL.
