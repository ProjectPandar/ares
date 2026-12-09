# Validate the loaded config before unsliced STL export

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) calls `DynamicPrintConfig::validate(true)` after composing loaded presets and before dispatching export (`src/OrcaSlicer.cpp:4277–4283`). If the map is nonempty, it reports the sorted `key: message` diagnostics and `CLI_INVALID_VALUES_IN_3MF` (−18), without writing an archive. This is not the print-time validation in `Print::validate`.

For a mixed 0.4/0.6 mm Snapmaker U1, a `100%` bridge width resolves against the largest nozzle but is bounded by the smallest (`src/libslic3r/PrintConfig.cpp:12584–12610`). The default process therefore fails loaded-config validation. A fixed width of 0.4 mm suffices for the unsliced export without changing the plate or filament.

The Rust destination is `ares-core::export_imported_stl_3mf` in `project/export/stl.rs`, with the shared `ProjectSettings::validate_loaded_config` (`options/validation/loaded.rs`, including `extrusion_width.rs`) on the composed settings. `ares-cli/src/export_3mf.rs` routes that error through the existing −18 CLI failure mapping. The unsliced STL writer remains a serializer of admitted settings, not a separate validator.

A paired CLI test uses a synthetic STL and flattened stock mixed U1 presets, checking the Native diagnostic, status and absent archive. Changing only the bridge width to 0.4 mm must permit both exporters to write a project. Saved-project export, sliced export, and print-time bed and filament checks retain their existing boundaries.
