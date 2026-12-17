# Export effective settings from a direct STL import

## Upstream contract

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`):

- `OrcaSlicer.cpp:1373,1381` parse `--load-settings` and `--load-filaments`. `:2280-2417` and `:2419` load each list without requiring either list to be non-empty, so none, settings-only, filaments-only, and complete preset sets are all valid. `OrcaSlicer.cpp:2118–2469` composes the machine, process, and filament files; the export consumes the resulting `DynamicPrintConfig`, after preparing the filament palette and flush matrix (`:3857–4023`), applying `FullPrintConfig` defaults (`:4250–4259`), and normalizing per-filament values. It does not use the settings of a sliced plate.
- `OrcaSlicer.cpp:1724–2010` loads every positional input. An STL contributes no config; each input's config is accumulated at `:1995`, and the later merge at `:4034–4056` merges geometry only. Consequently, one or multiple STL inputs with the same presets export the same settings document. `:3197–3205` sizes `different_settings_to_system` and `inherits_group` to `filament_count + 2`, which is two empty entries when no filament preset is loaded.
- Without preset files, the document is the static `FullPrintConfig` defaults plus export metadata: `name=project_settings`, `from=project`, the compatibility version, `filament_ids=[]`, `print_compatible_printers=[]`, `different_settings_to_system=["",""]`, and `inherits_group=["",""]`. Preset identities (`printer_settings_id`, `print_settings_id`, `filament_settings_id`) are absent unless the corresponding preset was loaded. Connection options are omitted.
- `OrcaSlicer.cpp:6326–6334` exports that config under the `project_settings` name with `from=project` and the compatibility version. `ConfigBase::save_to_json` (`libslicer/Config.cpp:1546–1602`) emits ordered keys, string scalars, and arrays of strings, with tab indentation and a terminating newline. File output and `--export-settings -` produce the same bytes.
- For `--export-settings FILE`, the action can run alone or with `--slice 0|1 --outputdir DIR`. The relative order of the actions is preserved. Standalone export does not slice and does not require `--outputdir`. A settings file exported before a failing slice remains written; an export ordered after a failing slice is not written.
- For `--export-settings -`, the JSON is written to stdout. The early compatibility check (`OrcaSlicer.cpp:1453–1467`) rejects `--slice` and incompatible transforms such as `--arrange` before importing or exporting; the rejected invocation uses the Native invalid-parameters diagnostic and exit/report path.

## Rust boundary

The direct STL CLI path in `ares-cli` admits one or more STL inputs and any preset subset: none, `--load-settings` only, `--load-filaments` only, or both. Saved 3MF export remains on its saved-project route; non-STL direct imports keep the existing rejection. The route reads its preset files through the same `read_stl_preset_files` path used by the loaded-preset slice route and obtains the effective config from the same `ares-core` composition used by `slice_with_load_settings_processed`. For multiple STL inputs the settings composition is independent of geometry, while the models still load and validate before the action.

Reuse the loaded settings boundary behind `profile_settings`, without serializing its UI-facing representation, and the saved-project export's `ConfigBase::save_to_json` rewrite for option encoding and document output. The CLI owns stdout and atomic file output. Do not derive the export from G-code or execute a slice just to obtain settings. CLI print-option overrides on the export route are not admitted here.

Compare live Native and Ares invocations through the public CLI:

- single and two STL inputs; no presets, settings-only, filaments-only, and complete presets;
- standalone file and stdout exports, including byte identity between one and two STL inputs;
- file export combined with slicing in both orders, including failing slice outcomes;
- rejected stdout combinations.

Compare JSON bytes, exit, stderr, artifact names, stdout, and the presence and stable content of `result.json` and `00000.log`.

Deferred: preset refresh/upgrade, non-STL direct imports, saved-project export changes, action combinations other than slicing, print-option overrides on this route, remaining stdout allowlist and diagnostics for flags not exposed by the direct STL adapter, malformed input and destination I/O failure parity, `--datadir`, and GUI plugin resolution.
