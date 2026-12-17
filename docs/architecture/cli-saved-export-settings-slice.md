# Saved 3MF slice with export-settings action

## Upstream boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) declares
`slice` as an integer CLI option (`PrintConfig.cpp:12780-12785`),
`export_settings` as a string CLI option (`PrintConfig.cpp:12882-12886`),
and `outputdir` as a directory CLI option (`PrintConfig.cpp:13147-13151`).
The CLI parser records actions in argv order (`OrcaSlicer.cpp:8220-8226`)
and executes them in that order (`OrcaSlicer.cpp:6297`).

The `export_settings` action serializes `m_print_config` to the requested
file, or to stdout for `-` (`OrcaSlicer.cpp:6326-6334`). The `slice`
action slices the selected plates (`OrcaSlicer.cpp:6441-6445`). With an
empty `outputdir`, the slice action uses a temporary G-code path instead
of writing a loose file (`OrcaSlicer.cpp:7186-7192`); a completed run
writes the final `result.json` once (`OrcaSlicer.cpp:8133-8136`).
When `export_settings` is `-`, the pre-input action check rejects any
action outside its allowlist, including `slice`, with
`CLI_INVALID_PARAMS` (`OrcaSlicer.cpp:1453-1467`).

## Ares boundary

Before this change, the direct CLI admitted `--export-settings` on a
saved 3MF only through the standalone early return in
`crates/ares-cli/src/direct_stl.rs:49-56`, which requires
`args.selection.is_none()`. With `--slice`, the input check at
`direct_stl.rs:67-77` rejected every single 3MF with the message
`--export-settings requires a saved 3MF project or one STL with loaded
presets`, even though the slice routes at `direct_project.rs` and
`slice_plates.rs` already load saved 3MF projects.

Without `--outputdir`, `needs_slice_destination`
(`crates/ares-cli/src/args/saved_transform.rs:52-73`) treated
`export_settings.is_some()` as requiring the `slice_destination` clap
group (`args.rs:108`), and treated plate 0 as requiring a destination.
`settings_export.rs` therefore handled only standalone no-slice export
and could write an action `result.json` that must not replace a slice
result.

## Included behavior

For one saved 3MF input with `--slice 0` or a one-based plate number and
`--export-settings FILE`:

- Run export-settings and slice as separate actions in argv order.
- When export-settings precedes slice, write `FILE` before slicing and
  keep it when the slice action fails.
- When slice precedes export-settings, slice first; write `FILE` only
  after the slice action succeeds, so a slice failure leaves it absent.
- Preserve the slice route's `result.json` (success or slice failure)
  instead of writing a standalone action result for the export.
- With `--outputdir`, keep the existing `plate_<n>.gcode`,
  `out/result.json`, and requested `settings.json` layout. Without
  `--outputdir`, write `settings.json` and `result.json` in the working
  directory and do not leave loose G-code.
- Preserve print overrides, loaded preset files, refresh options, and
  existing slice selectors (0, a selected plate, single or multiple
  plates) in both the exported JSON and the slice result.
- Keep `--export-settings -` combined with slice rejected by the existing
  action-conflict check with `CLI_INVALID_PARAMS` and its result report,
  with or without `--outputdir`.
- Keep standalone `--export-settings` without `--slice` unchanged.

The shared JSON construction uses `settings_export.rs` for the standalone
and combined action paths. Selected-plate slices apply the export action
inside the saved project route (`direct_project.rs`); all-plate slices
apply it inside the all-plate route (`slice_plates.rs`). Both routes
compute the export document before consuming the loaded project and
write it according to argv order.

## Deferred behavior

Native also accepts `--export-settings` together with `--export-3mf` on
a saved 3MF. That clap conflict at `crates/ares-cli/src/args.rs:148` is
independent of the slice action admission and is not changed here.
