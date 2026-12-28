# Empty nozzle-manual group template map timing

With an empty Nozzle Manual group, the upstream placeholder parser starts from
the configuration maps: `update_layer_related_config(0)` is undone by
`apply_print_config` (`GCode.cpp:3421,3562`) before the start G-code renders,
and `update_placeholder_parser_with_variant_params`
(`GCode.cpp:4129`) copies the configuration maps into the parser. In every
template `filament_volume_map` and `filament_nozzle_map` keep those
configuration values: the per-layer refresh only writes `filament_map`
(`GCode.cpp:10969`).

At the first layer, `before_layer_change_gcode` still runs before the layer
config update (`GCode.cpp:6693-6699`), so it sees the configuration
`filament_map` too. After `change_layer` (`GCode.cpp:6733-6746`), the first
`layer_change_gcode` and every later template (including the end G-code) see
the empty layer `filament_map`.

Ares previously switched a shared `AtomicBool` before the first layer's
`before_layer_change_gcode`, replaced all three maps instead of only
`filament_map`, and never reset it for a second emission of the same
traversal. The fix keeps a plain emission flag in the G-code writer state
(reset with each emission), flips it at the first layer's layer-change point,
and overrides only `filament_map` for an empty manual group. The placeholder
cache key includes the flag so its cached base config matches the active
layer map state.
