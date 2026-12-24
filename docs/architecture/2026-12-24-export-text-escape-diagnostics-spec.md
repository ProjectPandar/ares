# Export routes: preset text escape diagnostics, post_process gate, compatibility exit

Upstream boundary: `Config.cpp:983-990,1145-1165` (scalar `coString`
`set_deserialize` failure throws `BadOptionValueException` with
`Invalid value provided for parameter <key>: <raw>`; `load_from_json` logs a
generic exception and leaves `-1`), `OrcaSlicer.cpp:1800-1809` (`normative_check`
gates the embedded `post_process` rejection), `OrcaSlicer.cpp:3000-3004`
(`process_compatible == false` exits `CLI_PROCESS_NOT_COMPATIBLE` `-17` and
logs `run 3001: process not compatible with printer.`), and the settings/export
routes' shared CLI loader.

## Included

- Preset files read for `--load-settings`/`--load-filaments` validate scalar
  text escapes and scalar numeric/percent wire tokens at the same parse
  boundary as preset documents. A bad scalar logs `load_from_json: parse
  <label> got a generic exception, reason = Invalid value provided for
  parameter <key>: <raw>` then
  `operator():Can not load config from file <label>` to the CLI diagnostic log
  (when `--debug` is non-zero), exits `251` (`-5`) with the standard stdout
  line and `result.json`, and leaves stderr empty. The same check covers direct
  `--slice`, `--export-settings`/`--export-3mf` preset loading and the `slice`
  subcommand.
- Saved-project `--export-settings` maps `ProcessNotCompatible` through
  `slice_error_to_failure` (`-17`, family result, stdout line, empty stderr)
  and logs the process-not-compatible marker, matching slice/export-3mf.
- Saved-project export routes honor `--normative-check` for the embedded
  `post_process` gate: `CLIUnsliced3mf::admit`, saved sliced export, and the
  settings-export core entry points carry the flag instead of always
  validating.

- Export actions (`--export-settings`, plain `--export-3mf`, `--export-stl`)
  run the same `validate_loaded_config(..., true)` check as `--slice` before
  writing, returning `CLI_INVALID_VALUES_IN_3MF` (`-18`, exit 238) with the
  key-sorted range/domain map; scalar `Percent` values serialize with `%` in
  the range message.
- Preset documents apply `ConfigBase::load_from_json` substitutions for enum
  and bool values (including bool vectors), printing the Native
  `warning: <file>: value "<old>" for <key> is not valid, using "<new>" instead`
  line and recording `config_value_substituted` result warnings; non-string,
  non-array option values log `load_from_json: parse <file> error, invalid json
  type for <key>` and keep the default instead of failing.

## Deferred

- A machine with more nozzle diameters than extruder types makes Native log an undefined `unsupported ExtruderType=<number>` value; Ares does not log it.
- Project `load_from_json` generic-exception log line for embedded scalar
  escapes is not added to `00000.log` (the CLI exit/stdout/stderr/result/output
  files match); older vendor-miss log lines stay as they are.
