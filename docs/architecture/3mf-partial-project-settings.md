# Keep the loaded prefix of a 3MF settings document

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) reads
`Metadata/project_settings.config` before dispatching either settings export
or slicing (`src/OrcaSlicer.cpp:1737–1758,6326,6441`,
`src/libslic3r/Model.cpp:472`). Both actions can succeed after an option
fails to deserialize.

## Upstream boundary

`ConfigBase::load_from_json` visits JSON object members in key order. It
passes strings and joined arrays to `set_deserialize` after legacy handling
(`src/libslic3r/Config.cpp:600–622,875–935,979–987,1007–1058`). A failure
that escapes substitution ends the loop. The catch at `:1166–1171`
returns an error without undoing prior assignments. The 3MF extractor
records that error and returns to the importer, leaving the config in place
(`src/libslic3r/Format/bbs_3mf.cpp:2042–2045,2791–2810`).

- A float, integer, percent or float-or-percent scalar needs a readable
  numeric prefix. Failed extraction leaves the scalar at its default
  (`src/libslic3r/Config.hpp:844–854,1040–1050,1262–1274,1381–1393`).
  Later keys have no authored value. Normal composition and caller overrides
  still apply (`src/OrcaSlicer.cpp:4168,4250–4256`).
- A non-nullable numeric vector clears its contents before reading elements.
  `nil` throws after any earlier elements have been appended
  (`Config.hpp:932–958,1116–1136,1457–1478`). A first-element failure thus
  leaves an empty vector. Ordinary vector stream extraction does not check
  the scalar failure flag. Nullable elements keep their existing meaning.
- Substitutable bool and enum tokens do not interrupt the load
  (`Config.cpp:668–711`). Rejected JSON arrays follow Native's sorted-key
  cutoff in the [malformed-settings policy](ard-project-settings-malformed-reset.md);
  malformed `coStrings` wires retain that policy's documented reset.

## Rust boundary

Apply the cutoff in `crates/ares-core/src/project/raw_settings/deserialize.rs`
with the option definitions and wire decoders in `options/json_deserialize`.
Use the original key order before copying the embedded settings, collecting
substitutions, merging profiles or completing defaults. A rejected numeric
scalar and the remaining keys contribute no authored settings. Keep any
loaded vector prefix. Do not report a substitution for the cutoff itself.
The shared `project/load.rs` path supplies export and slicing. Keep normal
range validation, CLI overrides and FDM normalization unchanged.

Defer standalone preset JSON. `src/libslic3r/PresetBundle.cpp:8434–8441`
checks the error reason and treats the preset file as failed.

## Verification

Resave the existing Ender-3 project with live Native `--export-3mf`. Edit a
single embedded setting per input. Compare the complete `--export-settings`
output with live Native for `resolution` set to `nil`, `abc` or the empty
string, an invalid `skirt_loops` integer and a non-nullable
`slow_down_layer_time` vector containing `nil`. Compare a full slice through
the API and CLI with Native on the same resolution failure. Check that a
preceding authored setting survives while a later setting takes its default.
