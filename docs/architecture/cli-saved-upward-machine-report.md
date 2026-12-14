# Original printer compatibility in saved 3MF slice reports

A Bambu Studio or OrcaSlicer project carries a list of printers compatible
with its original printer. A successful slice reports that list even when
`--load-filaments` replaces a filament or `--load-settings` also supplies a
new machine and process. The rule applies to a selected plate and to
`--slice 0`.

## Source and timing

OrcaSlicer v2.5.0 `src/OrcaSlicer.cpp` lines 1758–1759 and 1820–1894
read the original system printer and `upward_compatible_machine` from the
saved project. A nonempty printer entry in `inherits_group` identifies
the system printer. Otherwise the CLI uses `printer_settings_id`.

For ordinary replacement, lines 2770–2772 and 2820–2842 look up
`profiles/BBL/machine_full/<original printer>.json`. A present file
supplies the list, including an empty list. A missing file keeps the
embedded values. Explicit refresh follows its own selection rules at
lines 2538–2557 and 2627–2666.

The CLI commits the ordered list after compatibility checks at line 3005,
before merging replacement presets. Whether a preset needs retained fields
is independent of this snapshot. The Linux writer at lines 535–551 omits
`upward_compatible_machine` from `result.json` when the list is empty.

## Observable cases

Slice a saved X1 Carbon project with a replacement filament, both alone
and alongside machine and process settings. Compare the report against a
live Native slice for plate 1 and all plates. Use distinct embedded and
supplied lists to expose a wrong source. An empty original list must stay
absent even when the supplied printer has compatible machines. Slicing
without replacement preserves the original report. Preset composition and
G-code generation stay unchanged.
