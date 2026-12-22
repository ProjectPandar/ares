# `.ini` config bundles (deferred)

## Scope

OrcaSlicer 2.5.0 retains legacy `.ini` parsing, but no CLI or 3MF input can
load a `[print:..]` / `[filament:..]` / `[printer:..]` / `[presets]` config
bundle. Ares therefore leaves bundle import/export unported and adds no
refusal test for input Native accepts.

## Upstream contract

- `PresetBundle.hpp:622-638` comments out `load_configbundle`,
  `export_configbundle`, and `export_current_configbundle`. Only
  `load_vendor_configs_from_json`, `export_current_configs`, and the
  `LoadConfigBundleAttributes` enum remain.
- `Config.cpp:850-862` (`ConfigBase::load`) accepts G-code and JSON files;
  `load_from_ini` is commented out, and other formats log
  `unsupported format for config file` and return empty substitutions.
- `Config.cpp:1173-1229` still implements `load_from_ini` and
  `load_from_ini_string` for legacy data. The only remaining caller is the
  3MF plater-config reader in `Format/bbs_3mf.cpp:2841-2852`, which selects
  JSON or legacy INI based on the embedded file format.
- `OrcaSlicer.cpp:1373,1381,2205-2295` reads `--load-settings` and
  `--load-filaments` through `load_config_file`; that helper only calls
  `load_from_json` and reports unknown config types instead of loading a
  bundle `.ini`.
- The shipped official and seeded profile trees contain no bundle `.ini`
  files. GUI bundle import/export and vendor profile selection are outside
  the CLI and headless 3MF surface.

## Native measurement

A synthetic bundle with `[print:my process]`, `[filament:my filament]`,
`[printer:my printer]`, and `[presets]` sections was passed to the pinned
official launcher through `--load-settings` with `--slice 0` and a valid 3MF.
Native exited `251` with `run found error, return -5, exit...` and wrote no
`result.json` or G-code. The same input cannot reach the `.ini` parser through
headless 3MF loading, and no current profile ships an `.ini` bundle.

## Decision

Defer `.ini` bundle loading, export, and preset-bundle metadata. Ares continues
to accept JSON presets on `--load-settings` and emits no distinct bundle
refusal path; an unported refusal would assert behavior for an input Native
also rejects. Revisit only if a reachable Native workflow begins loading
`[print:..]` bundle sections.
