# Load malformed values in settings and presets

A saved 3MF or standalone preset with valid JSON can contain an option
whose value the decoder rejects. The shared reader in
`crates/ares-core/src/project/raw_settings/deserialize.rs` and
`crates/ares-core/src/options/json_deserialize/substitutions.rs` applies
the Native rules below. In embedded project settings, a mixed-type array
and a broken string list reset only their own option instead; see
[the architecture decision](ard-project-settings-malformed-reset.md).

## OrcaSlicer boundary

Reference: OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).

- `src/libslic3r/Config.cpp:886-927,1048-1058` `parse_str_arr` rejects
  heterogeneous element types at any level and accepts only string
  leaves or recursively uniform arrays. Numbers, booleans, nulls,
  objects, and mixed string/non-string elements log
  `invalid json array for <key>` and `break` the option loop. Sorted keys
  after the rejected key are never applied and keep defaults; no
  substitution warning is emitted.
- `src/libslic3r/Config.cpp:899-921,1052-1058` joins homogeneous nested
  string arrays with `#` before `set_deserialize`; a valid array join
  that the option rejects (for example `monotonicline#monotonicline`)
  follows normal substitution behavior without breaking the loop.
- `src/libslic3r/Config.cpp:1060-1063` logs `invalid json type for <key>`
  for an object/scalar value and continues to later keys.
- `src/libslic3r/Format/bbs_3mf.cpp:2791-2810` reads embedded project
  settings through `load_from_json`; the malformed-array cutoff remains
  nonfatal. Standalone presets read the same function.
- A malformed `coStrings` wire (unclosed quote) throws through
  `Config.hpp:1225-1229`, `Config.cpp:173-212,618-622,1166-1171`: the
  option keeps the strings read before it, later sorted keys are never
  applied, and no substitution is emitted.
- The substitution model is Native's: `Config.hpp:240-280` defines the
  record, `Config.cpp:685-711` fills it with the option definition default,
  and `src/OrcaSlicer.cpp:520-533,1992` prints it and adds
  `config_value_substituted` to the result report. Native does not use it
  for the two reset inputs.

## Rust destination

`options/json_deserialize/substitutions.rs::load_embedded_values` is the one
reader of embedded values. On `!valid_str_array` it pushes
`invalid json array for <key>`, remembers the key and stops; only sorted keys
before it remain. Object values push `invalid json type for <key>`, remove the
option and continue. Uniform nested string arrays keep the existing
encoder/decoder and option substitution path.

With `reset_malformed` it first replaces an array with mixed element types or
an undecodable `coStrings` wire by the registered `PrintConfigDef` default,
records one substitution (the original wire text, for an array its compact
JSON) and reads on. `ProjectSettingsRaw::from_embedded_json` (project settings
of every route) sets it; `from_embedded_preset_json` (presets embedded in a
project) does not. Standalone presets are read by
`profiles/load_settings/sanitize.rs` and follow Native.

## Verification

- `bbl_malformed_settings.rs`: `upward_compatible_machine: ["ok", 1]` and an
  unclosed `different_settings_to_system`, with a valid authored option before
  and after the malformed key. Ares's exported settings and slice equal Native's
  for the valid counterpart, with one warning per reset on stderr and in
  `result.json`; the presets of all three kinds are compared with Native for the
  same malformed file.
- `project_scalar_string_arrays.rs`: string+number, number+string, string+null,
  a mixed nested array and `[true, 1]` reset only their option; nested uniform
  arrays, `[1, 1.5]`, numbers only, booleans only and an object value are
  compared with Native for the same file.
- `web/e2e/malformedProjectSettings.spec.ts` and `projectLoadWarning.spec.ts`:
  the scene keeps the later settings and the page names the replaced option.
