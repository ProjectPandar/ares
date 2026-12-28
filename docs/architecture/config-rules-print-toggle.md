# Print settings rules: `toggle_print_fff_options`

## Upstream boundary

`OrcaSlicer/src/slic3r/GUI/ConfigManipulation.cpp:769-1370`
(`ConfigManipulation::toggle_print_fff_options`) decides, for one process configuration
and a page context, which process settings are visible (`toggle_line`) and which are
enabled (`toggle_field`), with the English availability reason shown as the field tooltip.
It also renames `brim_width` (`set_option_label`, `:1035`) and normalizes values while
walking the rules (`:807-812`, `:865-866`, `:1310-1311`):

- `enable_arc_fitting` → `disabled` when extrusion-rate smoothing is active;
- `max_volumetric_extrusion_rate_slope_segment_length` → `1` when below `0.5`;
- `fill_multiline` → `1` when the sparse pattern does not support multiline infill;
- `overhang_reverse_threshold` → `0%` when internal-only overhang reversal is on.

The helpers used by the decisions come from the same upstream boundary:
`PrintConfig.hpp:141-199` (`is_separable_infill_pattern`,
`is_adaptive_infill_pattern`, `is_smoothable_infill_pattern`) and `:382-394`
(`is_tree`, `is_auto`). Printer facts come from the edited printer preset config:
`gcode_flavor`, `belt_printer`, `belt_slice_rotation`, `belt_slice_rotation_angle`
(tilt window `BeltBrim.hpp:49-50`), `machine_max_junction_deviation`,
`single_extruder_multi_material`, `wipe_tower_type`, `enable_belt_purge_tower`,
`purge_in_prime_tower`, and `DevPrinterConfigUtil::support_wrapping_detection` for the
printer type. `is_BBL_Printer` is the caller flag (`ConfigManipulation.hpp:44`).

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

`tools/config-rules-probe/` builds a native probe against the real pinned 2.5.0 source
without copying it: `build.sh` compiles
`OrcaSlicer/src/slic3r/GUI/ConfigManipulation.cpp` unmodified with stub wx/GUI headers
and mechanically cuts the `Tab.cpp:2400-2480` change-handler span between two source
markers into a generated include. The probe accepts one JSON case per line on stdin
(process config, printer facts, filaments, page kind, mode, scripted dialog answers)
and emits one JSON result per line: ordered `calls` (key, field/line/label, enabled,
index, reason/label), `events`, `messages` (text, title, buttons/labels, answer,
checkbox, changes after that answer), final `changed` keys and `changed_app_config`.
`ConfigManipulation.cpp` is always read from the pinned source at build time; no
stored original output is checked in.

The integration test drives the probe at run time and compares its output with
`print_fff_rules` on every option switched alone and on random configurations across
page kinds and printer facts (BBL, flat/tilted belt, Klipper, Marlin 2, multi-head).
