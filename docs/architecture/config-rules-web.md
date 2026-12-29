# Process settings rules in the browser

The settings pages call the core rules through one wasm entry point,
`configRules` (`crates/ares-wasm/src/config_rules.rs`). A field edit calls the
returned `editOption(key, value, original?, writer?)` directly
(`Tab::on_value_change` semantics): it evaluates the edited values, asks each
returned `DialogMessage` in order, and writes the edited value and the core's
corrections once at the end through `applyRuleChanges(..., writer)` (process
preset by default). `open` (`filament_update` for filament pages) runs only when
the page's loaded source changes — project, selected preset, filament slots or
filament page — not on every scene update, so a scene change while a question
is open keeps the question and its answer. Errors from the rule call or fact
loading are shown at the edited field (or the settings page for an open call),
keeping the last field states.

The request carries the effective page values, the raw printer option map, the
project facts computed by `PlaterSession::config_rule_project_facts`, the page
kind, mode, variant slot, caller-owned rule state, changed key and dialog
answers. Printer rule keys and plate filament selector keys are defined once in
`ares-core::config_rules` (`PRINTER_RULE_KEYS`, `PLATE_FILAMENT_SELECTOR_KEYS`);
wasm exposes the printer list through `configRulePrinterKeys`, used by the
printer panel and the rule facts loader. With selected presets, the filament
facts come from the selected/edited filament slots (catalog preset values and
slot mixed flags), not from the process page values; without a selection they
come from the open project's real slots. Unknown bookkeeping keys in a process
config map are ignored; malformed known option tokens are errors.

`useFieldRules` (`web/app/src/sidebar/fieldRules.tsx`) owns the call, dialog
queue and field states; the rules themselves stay in core. The field states
fold into hidden rows, disabled fields with the core reason as tooltip, and the
`brim_width` label override in `SettingsPages`/`OptionField`. Rows marked
`custom` without a real control (printer `extruders_count`, `Pre-slice
warnings`, `Modes`) are not drawn until slice (e)/the generic preset editor supplies them. Process
preset edits take no plater undo snapshot; the reset arrow goes through the
same `editOption` call. `RuleKind` accepts `object`, `part`, `heightRange` and
`filament`; the hook's `editOption` takes an optional writer so the
object/part/range pages and the generic filament editor can send edits and corrections
to their own configuration without touching the rule call.

The browser spec `web/e2e/settingsRules.spec.ts` computes expected dialog texts
and field states from the real wasm core (`web/e2e/configRulesOracle.ts`) and
covers spiral Yes/No with the answer taken back, disabled/hidden fields, the
layer-height Adjust/Ignore question, a silent correction, saving and reopening,
the don't-show-again preference, filament update checks/fields, selected
presets with two filaments, a failing rule call error, a scene change during an
open question, and the absent printer placeholder rows.
