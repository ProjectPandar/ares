# Sliced saved-project export writes the loaded config

Destination boundary: `crates/ares-core/src/project_slice/gcode_emit/archive.rs`
(the project-settings source of a saved archive plate) and
`crates/ares-core/src/project/export/project_settings.rs::write_raw`. This is a
source-cited correction of the saved-project sliced export, not a new
Ares-owned mechanism.

## Upstream behavior included

- `CLI::export_project` (`OrcaSlicer.cpp:8081-8082,8377-8405`) passes
  `m_print_config` to the 3MF writer, and
  `_add_project_config_file_to_archive` (`bbs_3mf.cpp:8198-8204`) serializes
  it unchanged. The plate G-code config block prints the same config.
- The only completion before export is
  `fff_print_config.apply(m_print_config, true); m_print_config.apply(fff_print_config, true)`
  (`OrcaSlicer.cpp:4253-4256`). It adds FullPrintConfig members only.
- None of these options is a FullPrintConfig member, so a saved project
  whose config lacks them exports without them:
  - `pellet_flow_coefficient` and the six `filament_retract_*` overrides
    (`after_wipe`, `length_toolchange`, `lift_above`, `lift_below`,
    `lift_enforce`, `restart_extra_toolchange`) are filament preset options
    (`Preset.cpp:1524,1542-1555`).
  - `compatible_process_expression_group` is created only by a filament
    preset load (`OrcaSlicer.cpp:3715-3729`) or by `add_if_some_non_empty`
    with a non-empty entry (`PresetBundle.cpp:385-396`).
- The CLI refresh route keeps supplying them from the loaded presets
  (`profiles/catalog/cli_metadata.rs`); that route is unchanged.

## Ares change

- A saved archive plate's project settings are the loaded raw config for
  every saved source (`Cli`, `Secure`, `CliRefreshed`). The unconditional
  `compatible_process_expression_group = [""]` and default
  `pellet_flow_coefficient` insertion is removed.
- `write_raw` no longer writes `["nil"]` for absent `filament_retract_*`
  overrides on the sliced route; absent options stay absent unless they are
  FullPrintConfig defaults.
- The web print-job export (`exportPlateSlicedFile`, `Plater::send_gcode`,
  `Plater.cpp:21240`) shares the saved route. A web-saved project already
  holds the plater's filament options; its expression group is stored only
  when some entry is non-empty (`PresetBundle.cpp:5826-5838`), which the
  export now keeps.

## Verification

Witness: live Native resaves of tracked non-BBL single-plate inputs (Prusa
MK4, Creality Ender-3), then `--slice 1 --export-3mf` on both sides. All
archive members must be equal, including `project_settings.config` and the
plate G-code config block.
