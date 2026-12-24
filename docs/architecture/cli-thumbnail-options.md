# Embedded thumbnail validation without a CLI callback

## Scope

`--slice` without a thumbnail callback keeps an embedded invalid `thumbnails`
string unchanged instead of rejecting the project, while a loaded preset file
with that invalid composite is still refused as an invalid preset file.

## Upstream contract (v2.5.0)

- `PrintConfig.cpp:10046-10073` (`handle_legacy_composite`) validates
  `thumbnails` with `make_and_check_thumbnail_list`, normalizes a valid list,
  and throws `BadOptionValueException` for an invalid one.
- `Config.cpp:1151-1167` loads the whole dictionary before the composite
  conversion; a thrown composite error leaves the parsed keys in the config
  (the raw thumbnail string) and reports the load reason.
- `OrcaSlicer.cpp:7188-7201` calls `export_gcode` with a null thumbnail
  callback, so `GCode.cpp:4319-4334` never validates or emits thumbnails for
  the CLI; the raw string is serialized in the config block unchanged.
- `Preset.cpp:1883-1889` rejects a preset file whose `load_from_json` returns
  a reason, ending as `CLI_CONFIG_FILE_ERROR` (251, `result.json`, empty
  stderr). The reason goes to the log only, with one line for every kind of
  error in the list (`PrintConfig.cpp:10058-10064`,
  `GCode/Thumbnails.cpp:609-621`).

## Ares destination

- `crates/ares-core/src/options/project_deserialize.rs`: keep the raw
  thumbnails when the composite conversion fails on project loads; keep the
  error for preset loading.
- `crates/ares-core/src/profiles/fragment.rs`: map an invalid preset
  thumbnail composite to `InvalidPresetFile` with its reason.
- `crates/ares-core/src/profiles/load_settings/sanitize.rs`: refuse the list
  while the Native-style command line reads the file, so the reason is logged
  and stderr stays empty.
- `crates/ares-cli/src/failure/mapping.rs`: print the reason on stderr for
  `ares slice` with `-o`, which has no log.

## Deferred

- Rendering or emitting thumbnails when a caller supplies images or enables
  rendering.

## Verification

Native-backed tests compare complete G-code for invalid and valid embedded
thumbnails, and exit code, stderr, output inventory and `result.json` for an
invalid loaded machine preset in both lanes.
