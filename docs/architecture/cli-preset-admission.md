# Preset admission differences on the CLI

## Scope

Align four CLI preset admission paths with upstream OrcaSlicer: `--datadir`
with an STL and one preset option, a filament file given in `--load-settings`,
explicit empty/unknown `type` or unsupported `from`, and a broken vendor
manifest beside a `from: system` file.

## Upstream contract (v2.5.0)

- The `--load-settings` loop (`OrcaSlicer.cpp:2280-2374`) has no requirement
  that both `--load-settings` and `--load-filaments` be present before a direct
  STL slice runs; it simply attempts to resolve each supplied file.
- A `filament` file in `--load-settings` passes `load_config_file`
  (`OrcaSlicer.cpp:2238-2255`) and is validated, but the settings loop only
  assigns `machine` and `process`, so the saved 3MF keeps its embedded
  selections (`OrcaSlicer.cpp:2280-2374`).
- `load_config_file` rejects an unsupported `from` with
  `operator():file <file>'s from <from> unsupported` (`OrcaSlicer.cpp:2228-2232`).
  An explicit empty or unknown `type` reaches `resolve_preset`
  (`OrcaSlicer.cpp:2109-2152`) and fails with
  `operator(): can not resolve preset <file>: Unsupported preset type: <type>`.
  Both end with `CLI_CONFIG_FILE_ERROR` (251, `result.json`, return code -5).
- For a `from: system` file, `resolve_preset_config` may load its nearest
  vendor manifest (`PresetBundle.cpp:618-647`). `resolve_preset_config_type`
  (`PresetBundle.cpp:689-722`) ignores a per-candidate manifest error and
  continues; when no candidate resolves, the type probe reports
  `Preset type could not be resolved` (251 with `result.json`). Its vendor
  parse log lines are the loader log already deferred by earlier work.

## Ares destination

- `crates/ares-cli/src/direct_stl/inputs.rs`: direct STL with `--datadir`
  still requires `--slice 0` and a single STL input, but no longer requires
  both preset options to be present.
- `crates/ares-core/src/profiles/load_settings/project.rs`: retain the saved
  3MF embedded config when the filament list is empty, even if no machine or
  process file was loaded.
- `crates/ares-core/src/profiles/load_settings.rs`: report unsupported `from`
  and explicit empty/unknown `type` as `InvalidPresetFile` with the upstream
  stderr text, so they map to `CLI_CONFIG_FILE_ERROR`.
- `crates/ares-cli/src/preset_sources.rs`: for a `from: system` file whose
  nearest manifest cannot be loaded, keep going without that vendor so the
  type probe reports the unresolved type.

## Deferred

- Collection loader log lines for the manifest parse error
  (`PresetBundle.cpp:618-647`).
- A typed `from: system` file with `inherits` inside a broken vendor manifest
  still reports the generic admission text rather than the manifest parse
  detail.

## Verification

Native-backed tests compare exit code, stdout, stderr, output inventory,
`result.json`, and complete G-code for each of the four admission paths in both
lanes.
