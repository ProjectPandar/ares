# Saved sliced project settings filament maps

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) keeps the
loaded project configuration separate from a plate's configuration when the
CLI slices and exports a saved multi-nozzle project. A selected Manual plate
receives a synthesized per-filament volume map for slicing, while
`Metadata/project_settings.config` keeps the maps loaded from the input (or an
explicit CLI override). The same separation applies to explicit
`--filament-map` and `--filament-nozzle-map`: they enter `m_print_config` but
plate setup and manual synthesis do not rewrite the project settings member.

## Source and destination

- `src/OrcaSlicer.cpp:1352` copies command-line options into
  `m_extra_config`. `src/OrcaSlicer.cpp:4168` applies those options to
  `m_print_config`, which starts as the loaded project configuration. Explicit
  `--filament-map`, `--filament-nozzle-map` and `--filament-volume-map`
  therefore enter `m_print_config` here; without a flag the loaded value stays
  unchanged.
- `src/OrcaSlicer.cpp:6770-6809` normalizes `-1` entries in the explicit
  `--filament-map` inside `m_extra_config` and applies the result to the plate
  (`:6809`); this does not update `m_print_config`. `:6869-6870` applies an
  explicit `--filament-nozzle-map` to the plate only.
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
- When `--filament-map`, `--filament-nozzle-map` or `--filament-volume-map` is
  supplied, write that original CLI value into `project_settings_raw` as
  `m_print_config` receives it at `:4168`, without plate normalization or the
  per-head synthesis applied to the plate map. In particular an explicit
  `--filament-map -1` stays `-1` in project settings while the plate/slice map
  uses the normalized value (`:6770-6809`).
- Without the flag, `project_settings_raw` keeps the loaded value.

## Included and deferred behavior

Included: the saved sliced export `Metadata/project_settings.config`
`filament_volume_map` on Manual multi-nozzle projects, including explicit
`--filament-volume-map`, `--filament-map` and `--filament-nozzle-map`
overrides (provided and all-plate selectors, preserving the original CLI
value including `-1`). The typed slice configuration, G-code config block,
grouping result, `plate_N.json` and plate metadata stay as before.

Deferred: automatic grouping map write-back; Nozzle Manual admission; plate
metadata serialization; and the separate sliced wipe-tower area issue.

## Checks

Resave the selected fixtures with the Native CLI, slice and export the same
saved input with both CLIs, and compare the `Metadata/project_settings.config`
member: `h2c-manual-hybrid/mixed-high-flow.3mf`,
`h2c-stock-nozzles/06-hf-right.3mf`,
`non-tower-retraction/h2c-outgoing.3mf`, the sibling
`cli-nozzle-volume-type/h2c-mixed-flow.3mf` (project settings member only),
`h2c-manual-hybrid/mixed-standard.3mf` and an all-plate `--slice 0` control.
Also compare the full project settings member for explicit overrides:
`h2c-manual-hybrid/mixed-high-flow.3mf` with selector `1` and
`--filament-map 1 --filament-volume-map 1`, `--filament-nozzle-map 1` or
`--filament-map -1`; and `cli-nozzle-volume-type/h2c-mixed-flow.3mf` with
selector `1` and `--filament-map 1,1 --filament-volume-map 1,0` or
`--filament-nozzle-map 1,0`, plus selector `0` with
`--filament-map 2,1 --filament-nozzle-map 1,0`. Keep the existing
selected-plate G-code and plate JSON comparisons passing in both Native
comparison environments.
