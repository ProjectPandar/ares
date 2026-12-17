# Saved 3MF export-settings with export-3mf action

## Upstream boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) declares
`export_3mf` as a string CLI option (`PrintConfig.cpp:12734-12738`),
`slice` as an integer CLI option (`PrintConfig.cpp:12780-12785`),
`export_settings` as a string CLI option (`PrintConfig.cpp:12882-12886`),
and `outputdir` as a directory CLI option (`PrintConfig.cpp:13147-13151`).
The CLI parser records actions in argv order (`OrcaSlicer.cpp:8220-8226`)
and executes them in that order (`OrcaSlicer.cpp:6297`).

The `export_settings` action serializes `m_print_config` to the requested
file, or to stdout for `-` (`OrcaSlicer.cpp:6326-6334`). The `export_3mf`
action records its output name in the action loop (`OrcaSlicer.cpp:6423-6425`);
the archive itself is written after every action completes
(`OrcaSlicer.cpp:7339-7340,8081-8087`), with `outputdir` prepended to the
archive name (`OrcaSlicer.cpp:7369-7371`). The `slice` action slices the
selected plates (`OrcaSlicer.cpp:6441-6445`). With an empty `outputdir`,
the slice action uses a temporary G-code path instead of writing a loose
file (`OrcaSlicer.cpp:7184-7190`); a completed run writes the final
`result.json` once (`OrcaSlicer.cpp:8133-8136`).

When `export_settings` is `-`, the pre-input action check rejects any
action outside its allowlist, including `slice` and `export_3mf`, with
`CLI_INVALID_PARAMS` (`OrcaSlicer.cpp:1453-1467`). Actions are checked in
argv order before transforms, so the reported conflicting flag is the
first non-allowlisted action in argument order.

## Ares boundary

`crates/ares-cli/src/args.rs:148` currently declares
`export_3mf` with `conflicts_with = "export_settings"`, so clap rejects
every combined invocation before dispatch. `args.rs:107-109` also groups
`export_3mf` with `outputdir` as a slice destination and with the model
export flags; neither requires changing for this pair.

All direct `--export-3mf` runs dispatch through
`crates/ares-cli/src/cli_info.rs:66-67` to
`crates/ares-cli/src/export_3mf.rs::run_direct`. That route exports saved
3MF projects through `export_3mf/saved.rs` when sliced and through the
unsliced `CliUnsliced3mf` branch in `export_3mf.rs` otherwise, but neither
branch calls `settings_export.rs`. The existing
`--export-settings -` conflict check lives only on the direct slice route
(`crates/ares-cli/src/direct_stl/export_settings.rs:16-38`) and is not
reached by the export-3mf dispatch. The action-order booleans returned by
`args.rs::parse` currently track only `export_settings` and `info`
against `slice`.

## Included behavior

For one saved 3MF input with `--export-settings FILE` together with
`--export-3mf FILE`, unsliced or with `--slice 0` or a one-based plate
number, in either argv order:

- Accept the combined flags without changing the other direct slice or
  export conflicts.
- For an unsliced export, write the settings JSON and the exported 3MF
  in the working directory, or under `--outputdir` when given, and write
  one action `result.json` beside the archive. Both argv orders produce
  the same files and setting values; the settings action runs before the
  archive is published.
- For a sliced export, run export-settings and slice as separate actions
  in argv order. When export-settings precedes slice, write `FILE` before
  slicing and keep it if slicing fails. When slice precedes
  export-settings, write `FILE` only after slicing succeeds, so a slice
  failure leaves it absent.
- Preserve the sliced export layout: with `--outputdir`, write
  `plate_<n>.gcode`, `out/result.json`, and the archive under the output
  directory; without `--outputdir`, write the archive and `result.json`
  in the working directory and do not leave loose G-code. Write the
  requested settings file at its own path in both cases.
- Validate the plate selection before the export-settings action, so an
  invalid plate leaves the settings file absent in either argv order.
- Preserve print overrides, loaded preset files, refresh options, and
  existing saved 3MF slice selectors in both the exported settings JSON
  and the exported archive.
- Reject `--export-settings -` combined with `--export-3mf` or `--slice`
  before reading input, with `CLI_INVALID_PARAMS`, its result report in
  the output directory or working directory, and no diagnostic log.
  Report the first conflicting action in argv order (`--slice` or
  `--export-3mf`), matching upstream's action-before-transform check.

The combined action handling belongs in the export-3mf route and shared
settings-export helpers. `crates/ares-cli/src/direct_project.rs` remains
unchanged.

## Unchanged behavior

Other direct-option conflicts (`repetitions`, `skip_objects`,
`clone_objects`, `load_filament_ids`, `export_stl`, and `export_stls`)
remain rejected, and standalone `--export-settings` without
`--export-3mf` keeps its existing layout and behavior.
