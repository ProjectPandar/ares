# P3 Rust plugin starter

The P3 SDK starts with an authoring guide and the standalone Rust package `plugins/rust-starter/`. The guide walks through declaring a capability and its option, selecting it in a project, and attaching it to a Rust caller. It links to the staggered and subdivided wall samples for structured edits and to the existing JavaScript final G-code guide. The starter uses the public imports from `ares_core::plugin` directly, as defined by ARD-0112 decisions 1, 2, 6 and 8. [Roadmap](../plugin-system.md#status) · [ARD-0112](ard-0112-plugin-host.md#decisions) · [JavaScript guide](plugin-js-meta.md)

## Capability

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) runs `psGCodePostProcess` after export in `src/slic3r/GUI/PostProcessor.cpp:266–313`. The starter registers only the existing `GCodePostProcess` step and accepts `HookInput::GCodePostProcess`. Its `tag` option is a print-scoped integer with default `1` and range `1..=9`. The hook reads the resolved value and appends `; ares-rust-starter tag=N` on a new line, ending in a newline. It preserves the complete input as a prefix and returns `HookEdit::ReplaceGCode`. A numeric option keeps the demonstration on a single comment line. [Final G-code policy](plugin-p1-gcode-post-process.md) · [Scoped option resolution](plugin-p1-option-overrides.md)

The project manifest contains `Ares Rust Starter;25d3a2e0-84b9-4f9e-b447-dc3602adeec1;ares-rust-starter`. Its `slicing_pipeline_plugin` array selects `ares-rust-starter`. A `print_plugin_config_overrides` entry can provide `tag` using that UUID, capability name, type `slicing-pipeline` and version `0.0.0`. The caller registers `capability()` in `PluginSliceSession` and supplies that session via `SlicerContext` to `slice_project_plate_processed`.

## Verification and CI

- Commit the manifest, lockfile, synthetic project fixture and public-API E2E first. An attached no-op capability declares the same step and option. The default and override exports must reach the callback and fail at the comment assertion. The unselected byte control must pass. The implementation commit binds the existing test witness to the starter constructor. The fixture and assertions stay frozen.
- Slice each case with deterministic metadata. Compare the attached and selected exports to the complete unattached export of the exact same project plus the expected default or override comment. For an empty selection, compare the entire export with and without registration. Retain the projects, exports and checksums for byte comparisons between the tests-only commit and the implemented starter. Run at CPU counts 1 and 4.
- Add the standalone package to the existing Linux Tier 1 non-parity loop for fmt, locked all-target Clippy and locked nextest. Keep the core, root workspace, release graph and two existing samples unchanged. The no-plugin output stays byte-identical and plugin-on output carries no OrcaSlicer parity claim.
