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

- `update_print_fff_config(config, facts, state, answers, checkboxes) -> ValueChangeOutcome`
- `check_layer_height(config, facts, answers, checkboxes) -> ValueChangeOutcome`
- `show_spiral_mode_settings_dialog(config, facts, is_object_config, answers, checkboxes)
  -> ValueChangeOutcome`
- `tab_value_change(config, facts, state, opt_key, answers, checkboxes) -> ValueChangeOutcome`
- `change_print_fff_config` / `open_print_fff_config` run the page change (or open), update and
  field rules with one answer cursor and state, returning messages, final changes, field calls,
  app-config writes and result.

`ValueChangeState` carries the caller-owned latches and remembered value:
`m_support_material_overhangs_queried` (once per supports-on page, reset when supports are off),
the function-static `s_mixed_sublayer_warned` (once per enabling, reset when off) and
`m_last_sparse_infill_rotate_template_value`. `ConfigManipulation::apply` re-runs
`update_print_fff_config` through the page's `load_config` callback unless a dialog is applying;
the port does the same through a guarded recursive update. Cancel answers follow the upstream
comparisons: update dialogs take the No branch, Tab dialogs keep the value, OK-only notices apply
their change. The Tab span now also ports the `enable_prime_tower`, `enable_wrapping_detection`,
`precise_z_height`, `timelapse_type`, `wipe_tower_no_sparse_layers`, `print_sequence` (I3) and
`sparse_infill_rotate_template` questions and the `layer_height` check.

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
batch JSON protocol records dialogs, scripted answers/checkboxes (including Cancel),
changes after each answer, final changed keys and changed app config. Sequence lines
sharing a `sequence_id` reuse one `ConfigManipulation` object and config, so the
random 3-6 step edit sequences compare latches, dialog order and changes at every step;
the probe callback re-runs `update_print_fff_config` on `apply` unless a dialog is open. `crates/ares-cli/tests/orca_parity/config_rules/`
drives the probe at run time (`ARES_ORCA_CONFIG_RULES_BIN`) and compares every
message field, answer change, final config diff, app-config write and result over
targeted cases for every dialog branch and random scripted configurations.
