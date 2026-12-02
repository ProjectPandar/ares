# Validate the loaded config before unsliced saved-project export

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) normalizes the composed project and preset config at `src/OrcaSlicer.cpp:4225–4259`. It runs `DynamicPrintConfig::validate(true)` at `:4277–4283` before dispatching 3MF export at `:6423–6425`. The range check at `src/libslic3r/PrintConfig.cpp:12634–12662` rejects an `extruder_printable_height` above the bound defined at `:1151`. The CLI prints the sorted diagnostics and returns `CLI_INVALID_VALUES_IN_3MF` (−18) without writing the archive.

The Rust destination is `export_saved` in `crates/ares-core/src/project/export/saved_presets.rs`. Apply `ProjectSettings::validate_loaded_config` to the typed and raw views of the composed project before serializing it. Route `InvalidValuesInProject` for unsliced export through the existing −18 mapping in `crates/ares-cli/src/export_3mf.rs`. This extends the same loaded-config check that already serves unsliced STL export. The adjacent generic mesh import and sliced export have their own admission paths.

Use a paired CLI test that exports a synthetic single-nozzle project and sets the embedded printable height to 2100 mm. The test checks exit status, structured code and message, the specific diagnostic, and absence of an output archive. The saved-preset export tests exercise valid input and preset replacement.

Cubicon export reaches an empty-vector exception in `src/libslic3r/Config.hpp:454–471` that terminates the upstream process. Ares preserves the diagnostic as a recoverable export error (−13) via `crates/ares-core/src/project/domain/profile_input/overlay.rs` and `crates/ares-cli/src/failure/export.rs`. The parity boundary excludes the upstream process abort.
