# Retained filament presets in CLI unsliced 3MF export

## Upstream boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) reads the saved filament name and its system parent from the project (`src/OrcaSlicer.cpp:1851–1893`). For a BBL-family archive without a printer switch, it resolves each unreplaced system filament through `PresetBundle::resolve_system_preset` (`OrcaSlicer.cpp:2775–2817`, `src/libslic3r/PresetBundle.cpp:724–756`). An unresolved slot retains its imported settings. Without `--uptodate` or a nonempty dirty column, the merge protects the project's existing keys other than the filament variant layout.

Resolved slots enter the shared filament merge even when no explicit preset flags were passed (`OrcaSlicer.cpp:3509–3510,3574–3577,3606–3607`). It writes `compatible_prints_condition` to the positional `compatible_process_expression_group` and applies vectors by slot and variant (`3723–3772`). The preset collection supplies `pellet_flow_coefficient` and the nullable retraction vectors (`src/libslic3r/Preset.cpp:1524,1542–1553`). `CLI::export_project` passes the resulting `m_print_config` to `store_bbs_3mf` (`OrcaSlicer.cpp:8081–8082,8391–8405`); the archive writer serializes it as `Metadata/project_settings.config` (`src/libslic3r/Format/bbs_3mf.cpp:6763–6766,8199–8204`).

## Ares boundary

For positional saved unsliced `--export-3mf` without explicit preset lists, supply the installation catalog from `crates/ares-cli/src/export_3mf.rs` to `CliUnsliced3mf` in `crates/ares-core/src/project/export/saved_presets.rs`. Use the existing catalog-backed retained filament merge from `profiles/catalog.rs` and `profiles/project_refresh` on the BBL-family project settings before serialization. The catalog-free saved-config approximation in `profiles/load_settings/project.rs` stays available to library callers without a catalog. Keep preset resolution and dirty-key policy in the shared merge; do not add defaults or a key list to the archive writer.

Direct STL and generic 3MF, explicit replacement or printer switch, `--uptodate` dispatch, geometry, sliced exports, and GUI/WASM security policy are unchanged.

## Verification

Generate a single-slot saved BBL-family project with an empty dirty list. Test a resolvable filament with the eight settings omitted, the same filament with all eight authored, and an unresolved filament with all eight omitted. Run Native first in the official and seeded lanes. Check that Native fills the omitted fields only in the resolved case and retains the authored values. Compare whole raw settings members and all other archive member payloads without normalization.
