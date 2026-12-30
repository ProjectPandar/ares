# Config rules: filament pages (OrcaSlicer v2.5.5)

Source pin: `3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a`.

## Upstream boundary

- `TabFilament::toggle_options` (`src/slic3r/GUI/Tab.cpp:5198-5350`) and
  `TabFilament::update_filament_overrides_page` (`:4649-4781`) for the Cooling, Filament,
  Setting Overrides and Multimaterial pages.
- `TabFilament::update` (`:5352-5373`) and `TabFilament::on_value_change`
  (`:5387-5447`); the filament branches of `Tab::on_value_change` (`:2235-2244`,
  `:2559-2571`).
- `ConfigManipulation::check_nozzle_recommended_temperature_range`,
  `check_nozzle_temperature_range`, `check_nozzle_temperature_initial_layer_range`,
  `check_adaptive_pressure_advance_model`, `check_filament_max_volumetric_speed`,
  `check_filament_ironing_spacing`, `check_chamber_temperature` and
  `check_chamber_minimal_temperature` (`src/slic3r/GUI/ConfigManipulation.cpp:90-284`), plus
  `MaterialType::get_temperature_range` / `get_chamber_temperature_range`
  (`src/libslic3r/MaterialType.cpp:8-140`).

## Destination

- `crates/ares-core/src/config_rules/filament/` owns the typed rules:
  `filament_toggle_options`, `filament_update` and `filament_change`. Inputs are the filament
  `DynamicPrintConfig`, `ConfigRuleFacts` (printer facts, `filament_page`, `project_bed_type`,
  variant index) and the ordered dialog answers/checkboxes; output is `ConfigRuleOutcome` or
  `ConfigChangeOutcome` (calls, messages, changes, fields).
- `FilamentRulePage` selects the active page. `ConfigRuleCallKind::Override` carries the
  Setting Overrides checkbox `enabled` and `checked` values alongside the field/line calls.
- `ares-wasm::config_rules` accepts the same request envelope with `call` =
  `filament_toggle` / `filament_update` / `filament_change`, `facts.filamentPage` and
  `facts.bedType`; the printer option map is parsed in core by `PrinterRuleFacts::from_config`.
- The web settings hook calls the same `configRules` bridge for `RuleKind = "filament"`.

## Included / deferred

Included: all page toggle/line calls and reasons of `TabFilament::toggle_options`,
the `initial_layer_fan_speed` reset, Setting Overrides checkbox/field/line rules, all
filament `check_*` warnings and corrections, retract before/after wipe clamping, pellet/diameter
conversion and the `filament_long_retractions_when_cut` warning.

Deferred: the object/part/height-range pages (`W29/TODO 690`), filament-printer compatibility
filters, `validate_custom_gcode_cb` reserved-keyword warnings, `PrinterTab`/extruder-count rules
(slice e), and the sidebar `auto_calculate_flush` recomputation side effect (it changes no
config option).

## Probe

`tools/chain-probe/config-rules.nix` compiles the real `ConfigManipulation.cpp` and the pinned
`Tab.cpp` filament spans (`filament_overrides_span.inc`, `filament_toggle_span.inc`,
`filament_update_span.inc`, `filament_on_value_change_span.inc`,
`filament_tab_diameter_span.inc`, `filament_tab_long_retractions_span.inc`) against the shared
stubs. The recipe imports the shared `expat.nix` and `common.nix`. The CLI parity test
`filament_rules_match_the_real_probe` compares targeted and random inputs step by step.
