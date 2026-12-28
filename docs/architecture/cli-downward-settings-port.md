# CLI `--downward-settings` machine loader and plate bounds

Upstream authority: OrcaSlicer v2.5.0-beta `345efec64c7b95a05ce5cf96df0dde66a158835c`.

`OrcaSlicer.cpp:4723-4895` loads each `--downward-settings` file with the same
`load_config_file` / `resolve_preset` path as `--load-settings`
(`:2205-2275`, inheritance and untyped probing), rejects a resolved type other
than `machine` or a source other than `system` with the zero return code path
at `:4745-4750` (recording `CLI_CONFIG_FILE_ERROR` text in `result.json`), then
derives printable geometry from the resolved config:

- `printable_area` uses the bounding box of every point when it has at least
  four points; a shorter/empty vector leaves the struct start values.
- `bed_exclude_area` and `wrapping_exclude_area` use points 0 and 2 for their
  offset and extent.
- `extruder_printable_area` with a matching `extruder_printable_height` length
  intersects the per-extruder boxes with the printable box and takes the
  minimum nullable height (`:4772-4800`).

`crates/ares-core/src/downward.rs` owns this port plus the plate check. The CLI
only reads preset files/sources and passes `LoadSettingsFile`/`LoadedPresetSources`
to `ares_core::load_downward_machine`. Plate sizes come from the
`plate_obj_size_infos` bounding boxes after `check_plate_wipe_tower`
(`:4540-4600`): a printable prime tower is merged with its brim into the plate
box; every saved plate contributes, including an empty plate's zero box.
The wrapping test uses the project's `enable_wrapping_detection` value.

## File order and resolution failures

`--downward-settings` processes one `;`-separated file completely before reading
the next (`OrcaSlicer.cpp:4736-4800`): existence check, read, JSON sanitization,
preset resolution, `from`/type/machine checks and geometry. A missing file
returns `CLI_FILE_NOTFOUND` (`253`) before any later file; a malformed first
file returns `CLI_CONFIG_FILE_ERROR` (`251`) without checking a later missing
path. A directory passed as a file is a read failure, which the original maps
to the silent `251` `CLI_CONFIG_FILE_ERROR` path.

`load_config_file` prints the resolver's reason (`Preset type could not be
resolved`, `...'s from ... unsupported`, `unknown config type ...`, `Preset was
not found in the loaded bundle`); the CLI preserves those messages, including
the upstream missing-newline variants, through `CliFailure` instead of
collapsing every error into `downward_config`. A valid non-machine file with a
non-system source still takes the zero-return `CLI_CONFIG_FILE_ERROR` path
(`:4745-4750`).

## Accepted document variants

- A preset without a string `name` resolves under a temporary catalog key and
  reports the empty machine name (`""`), as the original's lookup by `""` does.
- `extruder_printable_height` accepts the nullable wire spelling `"nil"`; the
  original's NaN height never lowers the intersection, while its area still
  participates.
- An unknown enum value (`printer_structure: "nonsense"`) is replaced by the
  option default, prints the substitution warning and records it in
  `result.json` before downward checking (`OrcaSlicer.cpp:2263`); action-time
  preset substitutions are reported even after the preflight seal.
- `printable_height` is used only when the document really has the option.
  A JSON number is not a valid option value and a missing key leaves height at
  `0`, so no machine matches; a missing `printable_area` creates the empty
  default option (zero box).
- Head printable areas intersect through `BoundingBox::merge(Point)`, which
  rounds each coordinate with `std::round`; the integer box can therefore be
  one unit larger than the decimal extent (a `20.6`-wide head area accepts a
  `21`-wide object).
