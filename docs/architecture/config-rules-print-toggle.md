# Print settings rules: `toggle_print_fff_options` (OrcaSlicer 2.5.5)

## Upstream boundary

`OrcaSlicer/src/slic3r/GUI/ConfigManipulation.cpp:769-1370` (v2.5.5, `3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a`)
(`ConfigManipulation::toggle_print_fff_options`) decides, for one process configuration
and a page context, which process settings are visible (`toggle_line`) and which are
enabled (`toggle_field`), with the English availability reason shown as the field tooltip.
It also renames `brim_width` (`set_option_label`, `:1035`) and normalizes values while
walking the rules (`:807-812`, `:865-866`, `:1312-1313`):

- `enable_arc_fitting` → `disabled` when extrusion-rate smoothing is active;
- `max_volumetric_extrusion_rate_slope_segment_length` → `1` when below `0.5`;
- `fill_multiline` → `1` when the sparse pattern does not support multiline infill;
- `overhang_reverse_threshold` → `0%` when internal-only overhang reversal is on.

The 2.5.5 rules differ from 2.5.0 in three places, all ported here:

- `bottom_shell_thickness` stays editable in spiral vase mode when there are bottom
  shell layers, with the bottom-shell reason (`:952`);
- `prime_volume` is disabled for the Type 1 tower (`:1226`, reason "The Type 1 prime
  tower takes the prime volume from each filament, on its Multimaterial page.");
- the Lightning-only angle rows also require nonzero sparse infill (`:1354`).

The helpers used by the decisions come from the same upstream boundary:
`PrintConfig.hpp:140-195` (`is_separable_infill_pattern`,
`is_adaptive_infill_pattern`, `is_smoothable_infill_pattern`) and `:381-392`
(`is_tree`, `is_auto`). Printer facts come from the edited printer preset config:
`gcode_flavor`, `belt_printer`, `belt_slice_rotation`, `belt_slice_rotation_angle`
(tilt window `BeltBrim.hpp:49-50`), `machine_max_junction_deviation`,
`single_extruder_multi_material`, `wipe_tower_type`, `enable_belt_purge_tower`,
`purge_in_prime_tower`, and `DevPrinterConfigUtil::support_wrapping_detection` for the
printer type. `is_BBL_Printer` is the caller flag (`ConfigManipulation.hpp:39`).

## Ares boundary (slice a)

`crates/ares-core/src/config_rules/` owns the UI-free port:

- `print_fff_rules(config: &mut DynamicPrintConfig, facts: &ConfigRuleFacts) -> ConfigRuleOutcome`
  is the single entry point. `ConfigRuleFacts` carries typed printer facts plus page
  kind, mode, variant index and the BBL flag. The process configuration is the existing
  core `DynamicPrintConfig` (registry defaults plus explicit values), so the same
  deserialization rules apply as on the preset wire.
- The port follows `ConfigManipulation.cpp:769-1370` in source order, split by topic
  into files below 400 lines under `config_rules/print_toggle/`. Each call is recorded
  in order as a typed `ConfigRuleCall`: `field` (enabled/disabled with reason), `line`
  (visible/hidden with reason) or `label` (`brim_width`). Reasons are the upstream
  English msgids. Value normalizations are applied to the passed configuration and
  reported as `ConfigRuleChange` entries (`key` and serialized token), matching the
  final changed-key diff of the original.
- The web layer (step 4) folds these calls into hidden rows, greyed fields with the
  reason tooltip, and the label override; no rule logic lives in JavaScript.

## Probe oracle

`tools/chain-probe/config-rules.nix` builds a native probe against the real pinned
source tree without copying it: the recipe compiles
`OrcaSlicer/src/slic3r/GUI/ConfigManipulation.cpp` unmodified with the stub wx/GUI
headers in `tools/chain-probe/config-rules/stubs/` and mechanically cuts the `Tab.cpp`
change-handler span between two source markers (v2.5.5 lines 2425-2506) into a
generated include. The recipe carries the single source pin and extracts the version
header from `version.inc`; it uses the `pkgs.orca-slicer.overrideAttrs` dependency set
and builds the standalone `config-rules-actions` binary without CMake configure. The CI
oracle variant is `config-rules` and exports `ARES_ORCA_CONFIG_RULES_BIN`. The probe
accepts one JSON case per line on stdin (process config, printer facts, filaments, page
kind, mode, scripted dialog answers) and emits one JSON result per line: ordered
`calls` (key, field/line/label, enabled, index, reason/label), `events`, `messages`
(text, title, buttons/labels, answer, checkbox, changes after that answer), final
`changed` keys and `changed_app_config`. `ConfigManipulation.cpp` is always read from
the pinned source at build time (v2.5.5); no stored original output is checked in.

The `orca_parity` test module under `crates/ares-cli/tests/orca_parity/config_rules/`
drives the probe at run time and compares its output with `print_fff_rules` on every
option switched alone, 500 random configurations by default (5000 with
`ARES_CONFIG_RULES_RANDOM=5000`), and contexts across page kinds and printer facts
(BBL, flat/tilted belt, Klipper, Marlin 2, multi-head).

Empty nullable float lists such as `"default_acceleration": []` and
`"default_jerk": []` are accepted by `load_project` and normalized to a single zero
element (`[Value(OrcaFloat(0.0))]`) before the rules; independently `float_at`/`bool_at`
also read an empty vector as `0.0`/`false` (the nullable-vector upstream fallback), so a
direct empty token cannot panic.
