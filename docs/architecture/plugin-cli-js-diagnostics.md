# CLI JavaScript plugin declaration diagnostic attribution

This note specifies the CLI attachment diagnostic boundary under [ARD-0112](ard-0112-plugin-host.md), [CLI plugin attachment](plugin-cli-attachment.md), and [JavaScript runner](plugin-js-meta.md):

- [CLI plugin attachment](plugin-cli-attachment.md) requires that a declaration or source file error identify the offending file.
- Previously, `PluginArgs::load` in `crates/ares-cli/src/plugin.rs` for `--ares-js-plugin` read `ares-gcode-js-runner.wasm` and mapped all `load_js_plugin` errors through `file_error(&runner, ...)`, blaming `ares-gcode-js-runner.wasm` whenever `--ares-plugin-declaration` contained malformed JSON or invalid option declarations (or failed with `No such file or directory` on the runner before reporting the bad declaration).
- Expose `validate_js_declaration` in `crates/ares-plugin-host/src/javascript.rs` (re-exported from `crates/ares-plugin-host/src/lib.rs`), delegating to `PluginDeclaration::parse` so both `gcodePostProcess` and `perimeters` steps are accepted while JSON syntax, size limits, duplicate option keys, and default/constraint validity are enforced.
- Call `validate_js_declaration(&config)` in `PluginArgs::load` before reading the JS source or `ares-gcode-js-runner.wasm`, mapping declaration errors to the declaration path, source I/O and UTF-8 errors to the JS source path, and runner I/O/digest/admission errors to the runner path.

## Verification

- `crates/ares-cli/tests/plugin_attachment.rs`: verify `--ares-js-plugin` reports the `--ares-plugin-declaration` path (and not `ares-gcode-js-runner.wasm`) for malformed JSON and invalid option defaults, while accepting `step: "perimeters"` declarations and attributing invalid UTF-8 JS source errors to the JS source file without writing output G-code.
