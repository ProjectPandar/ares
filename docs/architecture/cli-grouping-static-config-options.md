# Grouping and the options the static PrintConfig lacks

## OrcaSlicer v2.5.5 boundary

Source pin: `3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a`.

- `has_filament_switcher` is no member of the static `PrintConfig`. The grouping
  context reads it from `print->full_print_config()`
  (`ToolOrdering.cpp:1632-1633`), so the value of a project or of the command
  line counts. With the flag set, every AMS capacity is raised to the filament
  count (`:1635-1639`), and `select_best_group_for_ams` keeps its first
  candidate (`:1695`, `:1932`, `FilamentGroup.cpp:481-482`).
- v2.5.0 read the flag from the static configuration and therefore always got
  `false`. This is the one difference between the two versions here.
- `group_algo_with_time` is still read from `print->config()`
  (`ToolOrdering.cpp:1673`) and stays `false`.

## Rust boundary

`crates/ares-core/src/project_slice/gcode_emit/tool_ordering/filament_group/context/raw_options.rs`
loads `has_filament_switcher` from the raw project configuration, and
`context.rs` raises the AMS capacities. `group_algo_with_time` is read by no
grouping context or score path in Ares.

## Verification

`filament_group_switcher_capacity.rs` slices
`filament-group-flush-mechanisms/h2c_auto_flush_eight_pla.3mf` with
`--filament-map-mode 'Auto For Match'`, max nozzle counts `1,1`, nozzle
statistics `Standard#1;High Flow#1`, volume types `Hybrid,Hybrid` and
`--has-filament-switcher` `0` and `1`. Native groups the eight filaments as
`1,2,2,2,1,1,2,1` and `1,1,2,1,1,1,1,1`; the complete G-code and result of Ares
must match in both cases.
