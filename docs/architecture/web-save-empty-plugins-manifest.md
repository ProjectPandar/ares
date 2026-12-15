# Empty `plugins` manifest in the plater save

## Upstream contract

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).

- `plugins` is a print option: `coStrings`, default empty (`src/libslic3r/PrintConfig.cpp:6007`). It is listed in the print options (`src/libslic3r/Preset.cpp:1395`), so `full_fff_config` carries it.
- `ConfigBase::save_to_json` (`src/libslic3r/Config.cpp:1592-1602`) writes every option first. Then, only when `resolve_capability_fn` is set, it rebuilds the manifest:
  - `collect_plugin_manifest` (`Config.cpp:1666-1679`) resolves each plugin-backed option's capability through the resolver (`Config.cpp:1630-1664`). It skips empty values and capabilities that do not resolve.
  - An empty result erases `plugins` from the JSON. A non-empty result replaces it.
- **The GUI** installs the resolver unconditionally when the plugin manager initializes (`src/slic3r/plugin/PluginManager.cpp:137`, from `GUI_App.cpp:3635`). With no plugin installed, every capability fails to resolve, so a plater save (`Plater.cpp:20493`) writes no `plugins` key.
- **The CLI** never installs it. Its `--export-3mf` keeps the serialized option, `"plugins": []`.

Evidence: a real GUI run saved a Custom-only and a BBL project with no plugin installed, and neither save has `plugins`. Native CLI `--export-3mf` of the same save writes `"plugins": []` in both lanes.

## Rust boundary

- **Writer.** `crates/ares-core/src/project/export/project_settings.rs`, `write_secure`. It is the plater save's writer, reached through `PlaterSession::save_project*` → `write_plater_project` (`scene.rs`) and the public `export_project_3mf`. No CLI route calls it.
- **Rule.** The writer drops `plugins` when the manifest holds no reference (every entry empty, the empty list included). This is what `save_to_json` does when no capability resolves.
- **The ARD-0112 exception.** Ares resolves no OrcaSlicer plugin. The one non-empty manifest Ares produces is a WASM plugin attachment, and it stays as written. Plugin output makes no parity claim.
- **CLI routes.** `write_raw` and `write`, reached through `--export-3mf`, the STL export and the sliced archive, are unchanged. They keep `[]`, as Native's CLI does.

## Included and deferred

- **Included:** the empty manifest of a plater save.
- **Deferred:**
  - Rebuilding a non-empty manifest from plugin-backed options (`printer_agent`, `slicing_pipeline_plugin`). That needs GUI plugin resolution, which Ares does not port.
  - A non-empty OrcaSlicer manifest whose plugins are absent. The GUI would erase it; Ares keeps it as an attachment.

## Oracles that slice a browser save

The save omits `plugins`, but the GUI session still holds it.

- **The GUI on reopen.** `add_default_preset` builds the print preset with `apply_only(defaults, print_options)` (`src/libslic3r/Preset.cpp:1773`). `apply_only` creates every listed key with its definition default (`src/libslic3r/Config.cpp:491`), and `plugins` is a print option (`Preset.cpp:1395`). So `full_fff_config` holds `plugins = []` again, and `GCode::append_full_config` (`src/libslic3r/GCode.cpp:8272-8346`) prints `; plugins = `. The browser's live slice does the same.
- **A source probe.** A probe that applies the save onto `DynamicPrintConfig::full_print_config()` does not recompose the preset. `plugins` belongs to no static config (`src/libslic3r/PrintConfig.hpp`), so `full_print_config()` (`PrintConfig.cpp:10305`) lacks it. Such a probe would slice without the key.
- **Rule.** An oracle of that kind slices a copy of the save with `"plugins": []` added to `Metadata/project_settings.config` when the key is absent. This is the reopen default. Every other member stays byte-identical, and a non-empty manifest is left as written.
- **Oracles affected:** the extruder-clip restore probe (`web/e2e/extruderClipOracle.ts`, `runRestoreProbe`).

## Acceptance

1. **Failing-first web save** (`web/e2e/savePluginsManifest.spec.ts`), per lane:
   - Native CLI `--export-3mf` resaves a BBL parity fixture; the resave holds `"plugins": []`.
   - The browser opens the resave with the Bambu Lab printers installed and saves it.
   - The expected config is the GUI's `full_fff_config` for the resave, from the preset-select probe. The probe serializes through `save_to_json` without a resolver, so its `"plugins": []` is checked and then erased as the GUI's resolver does.
   - The saved `Metadata/project_settings.config` must equal that config.
2. **Core witness** (`crates/ares-cli/tests/project_preset_selection/secure_save.rs`). It compares the raw member with the probe's serialization. It now erases the probe's `"plugins": []` line, after asserting it is there, for the same reason.
3. **CLI witness** (`crates/ares-cli/tests/orca_parity/export_3mf/empty_plugins_manifest.rs`). It passes before and after the fix.
   - Native and Ares `--export-3mf` export `tests/parity/mesh-edge-pairing/cube-control.3mf`, whose config has no `plugins` key.
   - Native's config must hold `"plugins": []`, from its system presets.
   - The two `Metadata/project_settings.config` members must be byte-equal, in both lanes.
   - The existing `--load-settings` export tests cannot serve: with synthetic presets Native writes no `plugins` key.
