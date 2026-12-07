# Renamed system parents in `--load-settings`

A user process preset can inherit a system process by the system preset’s
previous name. When `--load-settings` opens the user preset, OrcaSlicer uses the
renamed system preset as its parent and stores the parent’s current name in
`inherits`.

## Upstream boundary

At OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`), the CLI
loads the system and user collections before resolving an inherited user file
by file identity. The system collection records the names declared in
`renamed_from` before the user collection loads. See
`OrcaSlicer/src/OrcaSlicer.cpp:2084–2105,2118–2157,2238–2241`,
`OrcaSlicer/src/libslic3r/PresetBundle.cpp:581–611,881–905,3343,3657–3663,8485–8487`,
and `OrcaSlicer/src/libslic3r/Preset.cpp:4466–4478`.

The user preset loader passes `inherits` to `find_preset2`. Its first lookup,
`find_preset`, checks the exact name before consulting the system rename map.
On a match, `normalize_inherits` writes the resolved parent’s current name
before the loader merges the child options into the parent configuration. See
`OrcaSlicer/src/libslic3r/Preset.cpp:1907–1932,3894–3915` and
`OrcaSlicer/src/libslic3r/Preset.hpp:361–373`.

## Rust boundary

`LoadedPresetSources::push_user_documents` in
`crates/ares-core/src/profiles/catalog/source_records.rs` currently skips a user
preset when `Catalog::parent_position` cannot resolve its `inherits` name.
`Catalog::admit_document` in `crates/ares-core/src/profiles/catalog/store.rs`
then fails to find the user preset by file identity.

For a user process with a renamed system parent, share the existing
catalog-backed `renamed_from` lookup used by `Collection::find` in
`crates/ares-core/src/profiles/project_selection/collection.rs`. Keep exact
names first and resolve the old name within the process collection. Store the
matched parent’s current name in `inherits` before composing the child. Use
that same parent for `different_settings_to_system` and continue to identify
the loaded child by its file. This slice covers a declared rename of an
installed system process used as the direct parent of a CLI-loaded user
process.

## Verification

Slice the `load-settings-3mf` compatible project using a user process with
`layer_height=0.21` and an installed system process named `Current Process`
with `renamed_from` set to `Previous Process`. Pass the child’s file through
`--load-settings`. Use `inherits=Previous Process` for the witness and change
only `inherits` to `Current Process` for the control.

Run Native first with both the official and seeded CI profiles. On the base,
Native exits 0, reports `return_code=0`, and writes G-code in both cases. Ares
exits 251, reports `return_code=-5`, and produces no G-code for the witness.
The control agrees on all three outputs. After the change, both cases must
match Native on the exit status, complete `result.json` with the existing
wall-clock normalization, and whole G-code with only the generator banner
removed. Run the existing `load_settings_cli::inherited_bookkeeping` cases in
both profiles to cover comparison against a resolved parent, the CLI’s
user-source key spelling, and the non-inherited routes.
