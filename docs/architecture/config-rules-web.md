# Process settings rules in the browser

The process settings pages call the core rules through one wasm entry point,
`configRules` (`crates/ares-wasm/src/config_rules.rs`), on opening a project or
preset, on every field change (with the edited key), and for each dialog answer.
The request carries the effective process values as `OptionMap` holds them, the
raw printer option map, the project-derived model/filament facts computed by
`PlaterSession::config_rule_project_facts`, the page kind (`global`, `object`,
`part`, `heightRange`, ...), mode, variant slot, the caller-owned rule state
(support-overhang and mixed-sublayer latches, remembered infill rotation
template), the changed option and any scripted dialog answers. The response
carries the folded field states (`enabled`, `visible`, `label`, `reason`), the
final config changes, the ordered dialog messages with their choices, the
app-config writes and the updated state. One core call (`change_print_fff_config`
or `open_print_fff_config`) runs `Tab::on_value_change`, the layer-height check,
`update_print_fff_config` and `toggle_print_fff_options` with one answer cursor
and one state.

`useFieldRules` (`web/app/src/sidebar/fieldRules.tsx`) owns the call and the
dialog queue: it shows each returned `DialogMessage` unchanged (title, text,
labels, optional "Don't show again"), sends the answer back and applies only the
core's final changes. The field states fold into hidden rows, disabled fields
with the core reason as tooltip, and the `brim_width` label override in
`SettingsPages`/`OptionField`; no field rule is implemented in TypeScript.
Answers for `no_warn_mixed_sublayer_variable_layer` are stored in the browser
`ares.config` preferences. Process preset edits take no plater undo snapshot,
as `Tab::on_value_change` takes none upstream; the arrow beside a field resets
its value through the same changed-key rule call. `applyRuleChanges` accepts a
writer so object, part and height-range pages can send corrections to their own
configuration instead of the process preset.

The browser spec `web/e2e/settingsRules.spec.ts` computes expected dialog texts
and field states from the real wasm core (`web/e2e/configRulesOracle.ts`), and
covers spiral Yes/No with the answer taken back, disabled/hidden fields, the
layer-height Adjust/Ignore question, a silent correction, saving and reopening,
the don't-show-again preference and undo/redo of a correction.
