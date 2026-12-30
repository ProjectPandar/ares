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
project facts, the page kind, mode, variant slot, caller-owned rule state,
changed key and dialog answers. Printer rule keys and plate filament selector
defaults are defined once in `ares-core::config_rules`
(`PRINTER_RULE_KEYS`, `PLATE_FILAMENT_SELECTOR_KEYS`); wasm exposes them through
`configRulePrinterKeys` and `configRulePlateFilamentSelectors`, used by the
printer panel and the rule facts loader. `PlaterSession::config_rule_scene_facts`
returns the scene facts (used filament ids, variable layer presence and the
project slots' filament facts) only when the scene changes; the app caches them
and the selected filament catalog facts and printer option map when the
selection or scene changes. With selected presets, the filament facts come from
the selected/edited filament slots (catalog preset values and slot mixed flags),
not from the process page values; without a selection they come from the open
project's real slots. Boolean option tokens follow upstream
(`Config.hpp:1927-1950`): presets use `1`/`0`, typed checkboxes send JSON
booleans, and textual `true`/`false` is invalid. Unknown bookkeeping keys in a
process config map are ignored; malformed known option tokens are errors.

`configRules` and `decodeConfigValuesJson` run in a second persistent small
worker (`web/app/src/sidebar/configRulesWorker.ts`, client
`configRulesWorkerClient.ts`) that shares the main thread's compiled WebAssembly
module; the main slicer worker keeps slicing during a rule edit. `useFieldRules`
(`web/app/src/sidebar/fieldRules.tsx`) and `RuleRunner`
(`configRuleRunner.ts`) own the call, dialog queue, cancellation and field
states; the rules themselves stay in core. Each loaded source has a token: a
new open cancels the old open and any active edit (closing its dialog and
applying no fields or writes), and each edit remembers its source and is
dropped if the source changes before it finishes. Edits run one after another,
reading the current draft from the store (or the writer's overrides) when each
starts. The rule dialog uses a modal `<dialog>`: Escape cancels through
`onCancel`, and `autoFocus` on the default button lets Enter press the focused
answer instead of forcing Yes. The field states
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
