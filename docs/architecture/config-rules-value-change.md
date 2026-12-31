# Process settings value-change dialogs and corrections (OrcaSlicer 2.5.5)

## Upstream boundary

At OrcaSlicer v2.5.5 (`3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a`):

- `ConfigManipulation::update_print_fff_config` (`ConfigManipulation.cpp:339-745`)
  normalizes invalid process values, asks the warnings/questions of the process
  pages, and applies the answer-dependent corrections in source order. Silent
  corrections include belt-printer raft/draft-shield reset, wrapping detection,
  Bambu Lab cone-tower reset, support overhang detection, support-style reset,
  invalid/mixed filament slot reset and the first-use mixed-sublayer warning flag.
  The question dialogs are the spiral-vase prompt, alternate-extra-wall choice,
  seam-slope start height reset, infill lock depth reset and fuzzy-skin mode choice.
- `ConfigManipulation::check_layer_height` and
  `ConfigManipulation::layer_height_out_of_range_dialog` (`:295-339`) report
  printer layer-height limits and optionally clamp `layer_height`.
- `ConfigManipulation::show_spiral_mode_settings_dialog` (`:1449-1468`) builds the
  spiral-mode warning text (with the I3 printer-structure suffix) and dialog
  buttons; object configurations use OK and force the YES branch.
- The `Tab::on_value_change` span (`Tab.cpp:2425-2506`) resets support style on a
  simple-mode support-type change and asks about non-soluble support filament,
  support-interface suggestions and enabling make-overhang-printable.

## Ares boundary

`crates/ares-core/src/config_rules/value_change/` owns the UI-free port:

- `update_print_fff_config(config, facts, answers, checkboxes) -> ValueChangeOutcome`
- `check_layer_height(config, facts, answers, checkboxes) -> ValueChangeOutcome`
- `show_spiral_mode_settings_dialog(config, facts, is_object_config, answers, checkboxes)
  -> ValueChangeOutcome`
- `tab_value_change(config, facts, opt_key, answers, checkboxes) -> ValueChangeOutcome`

`ValueChangeOutcome` carries the ordered `DialogMessage`s, the final changed
configuration tokens, app-config writes (the mixed-sublayer "do not warn" flag) and
the optional result (layer-height adjusted boolean or spiral dialog answer). Each
`DialogMessage` records the upstream English text, title, button kind and button
labels, the scripted answer, checkbox state, the changes applied after the chosen
answer, and the `choices` list with the changes each button answer would apply.
Facts extend `ConfigRuleFacts` with printer structure/layer-height limits, filament
presets (type, soluble, support), mixed-filament flags, model material names,
variable-layer presence, the no-warn app-config flag and plate filament slot values.
The update split is `value_change/update/early.rs` (resets, wrapping, spiral) and
`value_change/update/late.rs` (alternate wall, tower, support, filament slots,
mixed-sublayer warning, seam/lock/fuzzy corrections); the support Tab span is
`value_change/tab.rs`.

The files stay below 400 lines. Empty nullable float lists use the same loader normalization
and nullable fallback as slice (a) and never panic.

## Probe oracle and tests

`tools/chain-probe/config-rules.nix` builds the same `config-rules-actions` binary
from the pinned v2.5.5 `ConfigManipulation.cpp` and the extracted `Tab.cpp` span; its
batch JSON protocol records dialogs, scripted answers/checkboxes, changes after each
answer, final changed keys and changed app config. `crates/ares-cli/tests/orca_parity/config_rules/`
drives the probe at run time (`ARES_ORCA_CONFIG_RULES_BIN`) and compares every
message field, answer change, final config diff, app-config write and result over
targeted cases for every dialog branch and random scripted configurations.
