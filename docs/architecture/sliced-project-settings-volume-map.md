# Saved sliced project settings volume map

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) keeps the
loaded project configuration separate from a plate's configuration when the
CLI slices and exports a saved multi-nozzle project. A selected Manual plate
receives a synthesized per-filament volume map for slicing, while
`Metadata/project_settings.config` keeps the map loaded from the input (or an
explicit CLI override).

## Source and destination

- `src/OrcaSlicer.cpp:1352` copies command-line options into
  `m_extra_config`. `src/OrcaSlicer.cpp:4168` applies those options to
  `m_print_config`, which starts as the loaded project configuration. An
  explicit `--filament-volume-map` therefore enters `m_print_config` here;
  without the flag the loaded `filament_volume_map` stays unchanged.
- `src/OrcaSlicer.cpp:6819-6871` handles a positive plate selector on a
  multi-nozzle printer in Manual or Nozzle Manual mode. The Manual branch
  (`:6838-6864`) starts from `m_extra_config`'s `filament_volume_map` (created
  with its `Standard` default if absent), resizes it to the filament count,
  and replaces entries for fixed single-volume heads with that head's volume
  type while a Hybrid head keeps the entry. `:6866-6867` stores the result on
  the plate through `PartPlate::set_filament_volume_maps`
  (`src/slic3r/GUI/PartPlate.cpp:5838-5841`). This mutation touches the plate
  and `m_extra_config`, not `m_print_config`.
- `src/OrcaSlicer.cpp:6924-6926` creates the slicing configuration as
  `new_print_config = m_print_config`, then applies the plate configuration
  and `m_extra_config`. The grouping result and G-code use this configuration.
- `src/OrcaSlicer.cpp:7117-7132` copies final grouping maps back onto the
  plate only for automatic grouping modes. Manual mode keeps the map stored
  before processing.
- `src/OrcaSlicer.cpp:8081-8082` passes `&m_print_config` to the 3MF export.
  `src/libslic3r/Format/bbs_3mf.cpp:8199-8204` serializes that configuration
  as the project settings member.

In `crates/ares-core`, the saved path exports
`documents().project_settings_raw` (`project_slice/gcode_emit/archive.rs`),
while the selected-plate Manual synthesis in
`project/plate_config.rs::apply_cli_filament_maps` updates the typed slice
configuration (`settings.project.gcode.filament_volume_map`) used by grouping
and plate metadata. Keep these two destinations separate:

- The Manual synthesis updates only the plate/typed slice volume map; it must
  not rewrite `filament_volume_map` inside `project_settings_raw`.
- When `--filament-volume-map` is supplied, write that explicit value into
  `project_settings_raw` as `m_print_config` receives it at `:4168`, without
  the per-head synthesis applied to the plate map.
- Without the flag, `project_settings_raw` keeps the loaded value.

## Included and deferred behavior

Included: the saved sliced export `Metadata/project_settings.config`
`filament_volume_map` on Manual multi-nozzle projects, including explicit
`--filament-volume-map` overrides. The typed slice configuration, G-code
config block, grouping result, `plate_N.json` and plate metadata stay as
before.

Deferred: explicit `--filament-map` and `--filament-nozzle-map` writes to
`project_settings_raw`; automatic grouping map write-back; Nozzle Manual
admission; plate metadata serialization; and the separate sliced wipe-tower
area issue.

## Checks

Resave the selected fixtures with the Native CLI, slice and export the same
saved input with both CLIs, and compare the `Metadata/project_settings.config`
member: `h2c-manual-hybrid/mixed-high-flow.3mf`,
`h2c-stock-nozzles/06-hf-right.3mf`,
`non-tower-retraction/h2c-outgoing.3mf`, the sibling
`cli-nozzle-volume-type/h2c-mixed-flow.3mf` (project settings member only),
`h2c-manual-hybrid/mixed-standard.3mf` and an all-plate `--slice 0` control.
Also cover an explicit `--filament-map 1 --filament-volume-map 1` selection on
`h2c-manual-hybrid/mixed-high-flow.3mf` and compare its project-settings
`filament_volume_map`. Keep the existing selected-plate G-code and plate JSON
comparisons passing in both Native comparison environments.
