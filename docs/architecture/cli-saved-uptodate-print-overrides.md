# Saved 3MF `--uptodate` print overrides

## Rewrite boundary

Source: OrcaSlicer v2.5.0,
`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

Native parses direct print options into `m_extra_config` through
`DynamicConfig::read_cli` (`libslic3r/Config.cpp:1784-1916`,
`OrcaSlicer.cpp:8203-8211`), then applies them to the composed print
configuration after loaded presets and retained refresh:
`m_extra_config.apply(m_config, true)` at `OrcaSlicer.cpp:1352-1353`, the
late write to `m_print_config` at `:4166-4168`, dirty-key recording at
`:4170-4224`, and the plate-local reapplication at `:6924-6932`.

`--uptodate` is a print-side boolean (`libslic3r/PrintConfig.cpp:12793-12797`)
read into `up_config_to_date` at `OrcaSlicer.cpp:1581-1583`. It drives the
retained-project refresh branches at `:2539-2790`, including the unlisted-key
rule at `:2775-2791`, before the slice action runs at `:6297,6441-6445`.
Native has no route rejection separating `--uptodate` from direct print
overrides on a saved project slice. The effective order is saved project,
retained refresh, then direct CLI edit, with the same edit reapplied on the
selected plate copy.

## Ares boundary

`crates/ares-cli/src/args/print_options.rs:162-173` defines
`saved_project_route`. Its selected-saved-slice arm currently requires
`args.selection >= 0`, `args.outputdir.is_some()`, and `!args.uptodate`.
`resolve` (`:175-183`) folds that predicate into `admitted`, and the
`ArgumentConflict` at `:251-257` rejects the route with exit 2 when the
predicate is false. `crates/ares-cli/src/args/saved_transform.rs:230-238`
keeps `supports_saved_slice` separate and continues to exclude uptodate;
`crates/ares-cli/src/direct_project.rs:59,104-106` already forwards
`uptodate`, `uptodate_settings`, and `uptodate_filaments` into the core
loader for saved-project slicing.

## Included behavior

Admit the existing shared print-option bag on the positional single saved 3MF
slice route when `--uptodate` is present: `--slice 0` or positive
`--slice N --outputdir DIR`, with ordinary print options such as
`--printer-settings-id`, `--wall-loops`, and `--ironing-angle`. The route
keeps the existing option parser, operand validation, `ConfigOverrides`
handoff, refresh path, selected-plate application, report fields, and
G-code config block. Only the selected-saved-slice admission predicate
changes: the `!args.uptodate` restriction is removed from that arm while the
other terms and arms stay unchanged. No route is reshaped for export-3MF,
export-settings, direct STL, preset replacement, transforms, or arrangement.

Native reference behavior for the witnesses:

- `--slice 1 --outputdir out --uptodate --printer-settings-id census` on a
  saved MK4 or X1C project exits 0 and slices with the override applied.
- `--slice 1 --outputdir out --uptodate --wall-loops 2` and
  `--slice 1 --outputdir out --uptodate --ironing-angle 30` likewise exit 0
  and carry the overridden values into G-code and `result.json`.
- `--uptodate` without a print override, and a print override without
  `--uptodate`, remain accepted and unchanged.
- `--slice 0` and a positive plate selector on a multi-plate saved project
  apply the same override after refresh.

## Deferred behavior

No change to `--uptodate-settings` or `--uptodate-filaments` parsing or file
selection beyond what the existing `direct_project` path already does, no
change to `--load-settings`/`--load-filaments` replacement, no change to
plain 3MF without embedded presets, and no change to export-3MF,
export-settings, direct STL, inspect, resident-session, transform, or
arrangement admission. Exact Native diagnostics for malformed refresh files
remain the existing behavior.

## Witnesses

Use Native-resaved saved MK4 and X1C projects plus the saved two-plate
project; run identical argv Native-first in the official and seeded lanes.
Compare exit status, stdout, stderr, the complete `result.json` after
elapsed-time normalization, and the whole G-code after masking only the
producer generator line. Assert the effective footer values and dirty
columns for the overridden keys. Include the uptodate-only, no-uptodate
override, and slice-0/multi-plate selector controls.
