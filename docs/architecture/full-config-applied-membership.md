# Applied full-config membership for expression and pellet keys

Upstream `PrintConfig.cpp:2251-2256` registers `compatible_process_expression_group`
as `coStrings` with an empty default, and `:3275-3278` registers
`pellet_flow_coefficient` as `coFloats` with default `0.4157`. Neither is a
static `FullPrintConfig` member in `PrintConfig.hpp`; both enter the applied
dynamic configuration when preset composition supplies them:
`Preset.cpp:1524` includes `pellet_flow_coefficient` in the filament preset
option list, and `OrcaSlicer.cpp:3700-3740` writes filament compatibility
conditions into `compatible_process_expression_group`. `GCode.cpp:8338-8351`
serializes the applied dynamic configuration after `Print::apply`, omitting
nil and banned options rather than consulting a historical output-key list.

Ares keeps both registry entries `full_config_default=false`
(`options/registry/definitions/table/early.rs`,
`late_tail_after_pad.rs`). `options/config_export/full_config.rs` therefore
emits them when the applied raw configuration contains them, including
catalog-backed preset composition, and omits them when preset resolution did
not supply them (vendor-miss projects). Static `FullPrintConfig` defaults are
still emitted from registry defaults.

Catalog-backed Ares routes already produce the same applied membership as
Native; this slice adds complete-output regression coverage using the
catalog-backed public profile slice and the product CLI, preserving Native
repeat equality and vendor-miss omission controls. The previously partial
tests compared only footer regions or stripped CLI expression groups; they
masked the absence of catalog resolution in bare no-catalog API calls. No
typed default is promoted into export membership and no key is injected into
raw project load or saved 3MF export.

Included: complete-output membership tests for resolved H2C, unresolved
`orca_cli_ender3.3mf` and `spiral-off.3mf`. Deferred: any change to registry
defaults, full-config writer membership, preset catalog resolution,
saved-export raw membership, or slicing behavior.
