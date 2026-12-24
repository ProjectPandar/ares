# Filament and printer columns of `different_settings_to_system`

## Scope

Fill the process, filament and printer columns of `different_settings_to_system`
for CLI preset files and project overlays, preserve the column key order after
a printer switch, and emit the empty connection keys in `--export-settings`.

## Upstream contract (v2.5.0)

- `OrcaSlicer.cpp:2161-2208` (`cli_different_settings`) diffs a loaded preset
  config against its resolved parent and drops bookkeeping keys (`inherits`,
  `compatible_printers`, `compatible_prints`, the two conditions and the three
  `*_settings_id` keys).
- `OrcaSlicer.cpp:3227-3257` writes the printer column from
  `cli_different_settings(..., TYPE_PRINTER)` for a non-system loaded printer
  and leaves it empty for a system printer.
- `OrcaSlicer.cpp:3368-3378` does the same for the process column;
  `OrcaSlicer.cpp:3588-3605` does it for each loaded filament column.
- `OrcaSlicer.cpp:3440-3465` appends `compatible_printers` to the existing
  process column after a printer switch instead of moving it to the front.
- `Preset.cpp:1623-1626` lists `print_host`, `print_host_webui` and
  `printhost_*` among the printer preset options, so the default printer preset
  config carries them. A user printer preset resolved through the bundle
  inherits these empty keys; a loose system printer isn't resolved through the
  bundle and carries none.
- `OrcaSlicer.cpp:4250-4256` applies `FullPrintConfig` before
  `--export-settings` writes the config (`OrcaSlicer.cpp:6326-6334`,
  `Config.cpp:1564-1589`), which writes the keys present; `FullPrintConfig`
  itself doesn't add the printer-preset connection keys.

## Ares destination

- `crates/ares-core/src/profiles/load_settings.rs` and
  `crates/ares-core/src/profiles/load_settings/preset_names.rs`: compute the
  printer and per-filament diff strings from the admitted resolved preset and
  its stored parent, alongside the existing process string.
- `crates/ares-core/src/project/domain/profile_input/overlay/cli_bookkeeping.rs`
  and `stl_settings.rs`: write those strings into the printer and loaded
  filament columns, and append `compatible_printers` after the process keys.
- `crates/ares-core/src/project/settings_export.rs`: keep connection options
  that a loaded config already carries (the default printer preset config under
  a user printer) instead of filtering them out, while leaving absent ones out
  of full-config default completion.

## Deferred

- Presets loaded through `--uptodate-settings` / `--uptodate-filaments` keep
  their current project-key handling.
- Saved project files without CLI preset files keep their embedded columns.

## Verification

Native-backed tests compare exit code, stdout, stderr, file list, `result.json`,
complete G-code or the exported settings/3MF for typed and untyped presets on
an STL and a saved project, a filament-only load, a printer-only load, the
printer-switch column order, and `--export-settings` from an STL and a saved
project.
