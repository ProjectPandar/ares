# Preset JSON Sanitizer Post-Loop Legacy Derivations (`Config.cpp:990-1005,1066-1076`)

## Upstream Source Boundary
- **File**: `OrcaSlicer/src/libslic3r/Config.cpp`
- **Function**: `ConfigBase::load_from_json()` (`:983-1076`)
- **Behavior**: While iterating JSON string entries before legacy key rewrites, upstream records two composite legacy derivations:
  1. `support_type == "hybrid(auto)"` -> records `new_support_style = "tree_hybrid"` (`:991-995`) while `handle_legacy` rewrites `support_type` to `"tree(auto)"` (`PrintConfig.cpp:9800`).
  2. `wall_infill_order == "infill/outer wall/inner wall"` or `"infill/inner wall/outer wall"` -> records `is_infill_first = "true"` (`:996-1005`) while `handle_legacy` rewrites `wall_infill_order` to `wall_sequence` (`PrintConfig.cpp:9857-9868`).
  After the JSON key loop completes (`:1066-1076`), upstream applies `support_style = smsTreeHybrid` and `is_infill_first = true` unconditionally (for both standalone preset JSONs and `project_settings`), overriding any explicit `support_style` or `is_infill_first` present in the same JSON document.

## Ares Destination Boundary
- `crates/ares-core/src/profiles/load_settings/sanitize.rs` (`sanitize_preset_document`)

## Root Cause & Replacement
`sanitize_preset_document` ran `legacy_preset_field` (`handle_legacy`) on scalar string fields during `--load-settings` preprocessing, rewriting `wall_infill_order` -> `wall_sequence` and `support_type: "hybrid(auto)"` -> `"tree(auto)"` before downstream loaders ran `ProjectSettingsRaw::handle_legacy()`, dropping both derived fields (`is_infill_first` and `support_style`).

Track both derivations from the pre-rewrite `(key, text)` pairs in `sanitize_preset_document` and insert `"support_style": "tree_hybrid"` and `"is_infill_first": "1"` after `normalize_unknown_wire_substitutions(&mut fields)` so explicit-field substitution diagnostics remain intact and derived fields override explicit keys just like `Config.cpp:1066-1076`.

## Scope
- **Included**: `wall_infill_order` -> `is_infill_first` and `support_type: "hybrid(auto)"` -> `support_style: "tree_hybrid"` derivations through `sanitize_preset_document` (`--load-settings` CLI preset loading and export).
- **Deferred**: `different_settings_to_system` bookkeeping for embedded `project_settings` remains owned by `project/load/settings.rs`.
