# CLI malformed setting file report

## Upstream behavior

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) reads every
`--load-settings` and `--load-filaments` file through the `load_config_file`
lambda in `CLI::run` (`src/OrcaSlicer.cpp:2204-2276`). Files are handled one at
a time, settings first and then filaments. For each file the lambda checks that it
exists (`:2206-2209`, [cli-missing-setting-file.md](cli-missing-setting-file.md)),
then parses it with `ConfigBase::load_from_json` (`:2216`) before it moves to the
next file.

When the file is not valid JSON, nlohmann throws `parse_error` and
`load_from_json` logs at error level (`src/libslic3r/Config.cpp:1161-1164`):

```cpp
BOOST_LOG_TRIVIAL(error) << __FUNCTION__<< ": parse "<<file<<" got a nlohmann::detail::parse_error, reason = " << err.what();
```

It returns a non-empty `reason`, and the lambda logs again and returns
`CLI_CONFIG_FILE_ERROR` (`:2217-2220`):

```cpp
BOOST_LOG_TRIVIAL(error) <<__FUNCTION__<<  ":Can not load config from file "<<file<<"\n";
return CLI_CONFIG_FILE_ERROR;
```

The caller records and exits (`:2283-2287` for settings, `:2424-2428` for
filaments). The result:

* exit status 251;
* stdout `run found error, return -5, exit...`;
* empty stderr;
* `result.json` with `return_code` -5 and `error_string`
  `The input preset file is invalid and can not be parsed.`;
* two log records, written to `00000.log` or `--logfile` and suppressed at
  `--debug 0`. `file` is the argument as given:
  * `load_from_json: parse <file> got a nlohmann::detail::parse_error, reason = <what>`
  * `operator():Can not load config from file <file>`

Because each file is parsed before the next one is checked for existence, a
malformed file reports -5 even when a later file is missing.

Measured `what()` for a real preset cut after a line that ends a member with `,`:
`[json.exception.parse_error.101] parse error at line <L>, column <C>: syntax error while parsing object key - unexpected end of input; expected string literal`.
`L` is one more than the number of line feeds. `C` is one more than the number of
bytes after the last line feed.

## Ares boundary

`crates/ares-cli/src/preset_sources/export.rs::read_setting_files` is the Native
`load_config_file` reader. It is used by:

* the 3MF `--slice <n>`, `--slice 0` and STL slice routes;
* `--export-3mf` and `--export-settings` (`ExportPresets`);
* `--info` and the STL export reader.

It maps a missing file to -3 but does not parse. A malformed file is first parsed
later, in `preset_sources::load`, after every file has been read. That fails with
`Error: invalid preset JSON: …` and exit 1, and it writes neither `result.json`
nor log records. It also reports a later missing file (-3) before the malformed one.

## Change

* `read_setting_files` takes the diagnostic log
  (`Option<&mut DiagnosticLog>`). After reading each file, it validates the JSON,
  skipping a UTF-8 byte order mark as nlohmann does. On a syntax error it
  writes both records and returns `CliFailure::invalid_preset_file`, before
  the next file is read.
* `DiagnosticLog::malformed_setting_file(file, reason)` writes the two records
  at error level.
* The nlohmann reason is reproduced only for the measured case: end of input
  where the innermost open container is an object and the last token is `{` or
  `,`. Other syntax errors keep serde_json's description in the first record.
* `ExportPresets::load` takes the log. `ExportPresets::read` takes
  `&mut DirectSliceArgs` for `--export-settings` and `--info`. `--export-3mf`
  calls `load` with the argument fields, because its input models still borrow
  the arguments. The STL export reader passes its request's log.
* `slice_plates::run` reads its two lists through a new `PlateOptions` method in
  `slice_plates/options.rs`, which passes the plate log. The progress pipe now
  moves out of the options after that read; its saved-project check before the
  read borrows it in place. `slice_plates.rs` shrinks to 398 lines.

## Verification

The parity test is `crates/ares-cli/tests/orca_parity/cli_malformed_setting_file.rs`,
a child of `cli_exit_channels.rs`. Its inputs are real compat17 presets cut
after a member line:

* `filament-generic-pla.json` after line 4;
* `process-compatible-excluding.json` after line 9.

Each case requires from Native exit 251, the -5 stdout, empty stderr, and a log
holding the parse record and ending with the load record. It then compares Ares's
exit status, stdout, stderr, the working-directory inventory, the complete
`result.json` and the log bytes. Cases:

* the X1C stock project with the cut filament as a relative path, and with the
  cut process as an absolute path;
* the MK4 stock project with the cut filament;
* the cut process before a missing filament file, where Native reports -5;
* the cut process before a missing file later in the same settings list;
* the cut filament in the second filament slot;
* an STL with a real machine, the cut process and a real filament;
* `--export-3mf`, and `--slice 0`, with the cut filament;
* `--debug 0`, a control where both engines exit -5 and write no log.

The test runs in both the official and seeded lanes.

## Deferred

* Other nlohmann messages: errors inside strings, numbers or arrays, and unexpected
  characters. Ares exits -5 with the same records, but the reason text comes from
  serde_json.
* JSON that nlohmann and serde_json judge differently.
* Checks that Native runs on each file after parsing, before the next file:
  `from` (`:2228-2231`), type and `resolve_preset` (`:2238-2242`). When one of
  these fails and a later file is missing, Ares still reports the missing file.
* `--uptodate-settings` and `--inspect-mesh` read through `read_preset_files`
  (see [cli-missing-setting-file.md](cli-missing-setting-file.md)).
