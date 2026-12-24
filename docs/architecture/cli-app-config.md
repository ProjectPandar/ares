# AppConfig parsing and the CLI preset collection

## Scope

Load `OrcaSlicer.conf` as upstream `AppConfig::load` does for CLI preset
resolution: parse the first JSON object, ignore trailing checksum or garbage
text, and treat a structurally invalid document as an invalid app config that
falls back to the default user folder.

## Upstream contract (v2.5.0)

- `AppConfig.cpp:805-890`: the non-Windows loader parses the config JSON and
  logs `Failed to parse configuration file ...` on a parse error; the Windows
  path strips a trailing checksum before parsing.
- `AppConfig.cpp:865-1000`: a parse error or a type error while walking the
  JSON (`presets` scalar values must be strings, `models` entries must carry
  string `vendor`/`model` and nozzle data, `calis`/`orca_presets`/
  `local_machines` structural types) makes `AppConfig::load` return an error.
- `OrcaSlicer.cpp:2088-2103` (`ensure_cli_preset_bundle`): an invalid app
  config logs a warning, resets the config, and continues with the default
  user folder. The warning is a log line, not stderr.
- A syntactically valid config with trailing text or checksum keeps its
  `app.preset_folder`; an invalid one selects `user/default`.

## Ares destination

- `crates/ares-cli/src/preset_sources/app_config.rs`: parse the first JSON
  value with `serde_json`'s stream deserializer and validate the same sections
  as `AppConfig::load`, returning the selected preset folder.
- `crates/ares-cli/src/preset_sources.rs`: use the helper when loading user
  presets, without printing the invalid-config warning to stderr.

## Deferred

- AppConfig backup recovery on Windows (`AppConfig.cpp:817-850`).
- Full storage of `calis`, `orca_presets` and `local_machines`; only their
  structural validation affects the CLI preset folder.

## Verification

Native-backed tests compare exit code, stdout, stderr, output inventory,
`result.json`, and complete G-code for a valid config, a trailing checksum
line, trailing garbage, a non-string `presets` value and a malformed `models`
entry in both lanes.
