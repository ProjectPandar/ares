# Spiral vase CLI setup validation

Base `d2ff8dd4cf605bc20e8d6a5da6192836ca0b7395`, OrcaSlicer v2.5.0
`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

## Upstream boundary

`CLI::setup` validates the CLI config before loading any model
(`OrcaSlicer.cpp:8230`, `m_config.validate(true)`), prints
`Params in command line error: ` plus one `<key>: <message>` line per
entry of the ordered error map (`OrcaSlicer.cpp:8244-8251`), and
`CLI::run` turns setup failure into `setup params error` with exit
`CLI_INVALID_PARAMS` (`OrcaSlicer.cpp:1329-1332`, 254 on Unix).

`DynamicPrintConfig::validate` (`PrintConfig.cpp:10677-10692`) builds a
`FullPrintConfig` from defaults, applies the CLI values over it, and
calls `Slic3r::validate` (`PrintConfig.cpp:12415-12691`). The
spiral-vase block (`PrintConfig.cpp:12554-12582`, `under_cli` only)
rejects `wall_loops != 1`, `sparse_infill_density > 0`,
`top_shell_layers > 0`, `enable_support`, and
`enforce_support_layers > 0` while `spiral_mode` is on, each with
`Invalid value when spiral vase mode is enabled: <value>`.

## Ares boundary and audit

The spiral checker already exists as
`SliceOptions::validate_spiral_vase_cli_options`
(`crates/ares-core/src/options/validation/spiral_vase.rs`), mirroring
the five upstream keys and messages, reading registry defaults for
absent companions (`validation/helpers.rs`). It sits behind
`validate_print_config(under_cli)` (`validation/dispatch.rs`) ->
`validate_fff_options` (`validation/aggregate.rs`), which has no
caller: the loaded-config path calls `validate_fff_options(false)`
(`validation/loaded.rs:280`). The existing CLI-setup checks in
`ConfigOverrides::validate_cli_config`
(`crates/ares-core/src/options/overrides.rs`) cover per-key thresholds,
enum domains (gcode flavor and infill patterns, via
`collect_cli_enum_errors`), and present-key ranges, but no cross-key
spiral check, so `--spiral-mode=1` alone slices successfully instead
of failing at setup.

The dead dispatch is not wired wholesale, for two measured reasons:

1. It is not a complete port of `Slic3r::validate`: the bed-exclusion
   collision block (`PrintConfig.cpp:12445-12463`) and the
   mixed-filament block (`PrintConfig.cpp:12666-12684`) have no
   counterpart in `validate_fff_options`, and its range loop
   (`validate_loaded_range_options`) iterates present keys only,
   where upstream iterates every config key
   (`PrintConfig.cpp:12618-12664`, defaults are in range by
   construction, so the visible difference is only for keys the
   dispatch would newly materialize).
2. Wiring it would change setup outcomes for blocks whose CLI-setup
   behavior was not measured row by row here: firmware-retraction
   compatibility (`PrintConfig.cpp:12482-12493`,
   `validation/firmware_retraction.rs`), skirt height
   (`PrintConfig.cpp:12520`, `validation/flow.rs`),
   extrusion-width bounds (`PrintConfig.cpp:12584-12616`,
   `validation/extrusion_width.rs`), and the basic/flow/clearance
   blocks where present-key threshold checks already cover the
   current setup surface (`PrintConfig.cpp:12418-12444`,
   `12523-12553`). Those blocks are deferred; the dispatch stays
   untouched.

## Included behavior

Merge the existing spiral checker into
`ConfigOverrides::validate_cli_config`, the single setup-validation
entry shared by direct argv (`args/print_options.rs`) and
`slice --overrides` (`main.rs`): build the typed view from the six
spiral-related override tokens (decoded with the registry kinds),
run `validate_spiral_vase_cli_options` (absent companions fall back
to registry defaults, matching the upstream defaults-plus-CLI view),
and merge its errors into the collected setup errors without
overwriting earlier diagnostics for the same key (upstream inserts
the spiral block before the range loop and `emplace` keeps the first
message per key). Reporting already prints
`Params in command line error: `, the ordered `key: message` lines,
and `setup params error`, then exits -2 with an empty output
directory.

Deferred: loaded-config validation keeps `under_cli=false` (the GUI
correction-dialog path for saved spiral projects is unchanged), the
other `Slic3r::validate` blocks listed above stay unwired at CLI
setup, and the unrelated duplicate bare-Z line divergence on saved
spiral fixtures is not part of this slice.

## Parity witnesses

Direct-STL CLI route, Native first, both lanes (official and
seeded; setup results are lane-identical):

- `--spiral-mode=1` alone: exit 254, empty output, diagnostics
  `sparse_infill_density: ...: 20.000000`,
  `top_shell_layers: ...: 4`, `wall_loops: ...: 2` in map order.
- Compatible companions plus `--wall-loops=2`, `--enable-support=1`,
  or `--enforce-support-layers=2`: exit 254 with the single matching
  diagnostic and empty output.
- Compatible companions (`--wall-loops=1
  --sparse-infill-density=0% --top-shell-layers=0`): both engines
  slice, whole report and G-code equal.
