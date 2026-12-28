# Grouping reads static PrintConfig-only options as false

## OrcaSlicer v2.5.0 boundary

Source pin: `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

- `ToolOrdering.cpp:1464-1468` implements `cfg_bool` with
  `config.option<ConfigOptionBool>(key)`. The grouping context is built from
  `print->config()` (`ToolOrdering.cpp:1537-1557`), the static `PrintConfig`,
  which has no `has_filament_switcher` or `group_algo_with_time` member
  (`PrintConfig.hpp`; see also `WipeTower.cpp:2018`). Both lookups therefore
  return null and `cfg_bool` returns its default `false`.
- Consequently the AMS-capacity override at `ToolOrdering.cpp:1567-1572`
  never fires even when a project or CLI sets `has_filament_switcher = 1`, and
  the print-time term at `:1604` stays disabled for `group_algo_with_time = 1`.
  `select_best_group_for_ams` also sees the false flag (`:1626`, `:1854`).
- Other consumers read the full configuration and keep the configured value:
  `GCode.cpp:1559-1567`, `GCodeProcessor.cpp:3168,3379`, and `Print.cpp:5323`.

## Rust boundary

`crates/ares-core/src/project_slice/gcode_emit/tool_ordering/filament_group/context/raw_options.rs`
loaded `has_filament_switcher` from the raw project config, and
`context.rs` raised every AMS capacity to the filament count when it was true.
Remove the key from the grouping context option list and delete the capacity
override. `group_algo_with_time` is not read by any grouping context or score
path in Ares; keep it confined to runtime configuration/export and the
non-grouping readers.

## Verification

Use `filament-group-flush-mechanisms/h2c_auto_flush_eight_pla.3mf` with CLI
overrides: `--filament-map-mode 'Auto For Match'`, max nozzle counts `1,1`,
nozzle statistics `Standard#1;High Flow#1`, volume types `Hybrid,Hybrid`,
flush multipliers `0.8,1.2`, Saving prime mode, tower enabled, map
`2,2,2,1,2,2,1`, dynamic map enabled, fast support purge, skip points 0, and
`--has-filament-switcher` set to `0` and `1`. Both flag values must match
Native's complete G-code and result; the project still uses eight filaments and
the grouping map remains `1,2,2,2,1,1,2,1`.
