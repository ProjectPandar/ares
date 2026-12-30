# Load malformed settings the way Native does

A saved 3MF or standalone preset with valid JSON can contain an option
whose value the decoder rejects. The shared reader in
`crates/ares-core/src/project/raw_settings/deserialize.rs` and
`crates/ares-core/src/options/json_deserialize/substitutions.rs` applies
the Native rules below to project settings and printer/process/filament
presets alike. See [the architecture decision](ard-project-settings-malformed-reset.md).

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
  `Config.hpp:1225-1229`, `Config.cpp:173-212,618-622,1166-1171`. Ares
  keeps the existing deliberate reset-with-substitution for that case
  (`ard-project-settings-malformed-reset.md`); Native does not emit a
  substitution for it.

## Rust destination

`options/json_deserialize/substitutions.rs::load_embedded_values` keeps
one rule for every embedded reader: on `!valid_str_array`, push
`invalid json array for <key>`, remember the key, and stop; retain only
sorted keys before that key. Remove the per-route `reset_mixed` special
case and make project settings and presets call the same entry point in
`project/raw_settings/deserialize.rs` (and the CLI archive config path).
Object values push `invalid json type for <key>`, remove the option, and
continue. Uniform nested string arrays keep the existing encoder/decoder
and option substitution path.

## Verification

Run Native and Ares `--export-settings` and complete slicing for each
array shape: string+number, number+string, string+null, homogeneous
nested arrays, mixed nested arrays, `[1, 1.5]`, `[true, 1]`,
numbers-only, booleans-only, and `{...}` object value, with an authored
option before and after the tested key in sorted order. Repeat on
printer (`--load-settings` machine), process (`--load-settings` process)
and filament (`--load-filaments`) presets. Compare exit status, stderr,
settings JSON and complete G-code. The 16-point unreachable list and
remaining open roadmap items are tracked separately.
