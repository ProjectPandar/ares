# Sliced `--export-3mf` with foreign project settings

## Upstream boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`):

- `src/OrcaSlicer.cpp:1742-1758`: the first positional `.3mf` is loaded with
  `LoadConfig`, then `Model::read_from_archive` selects the Prusa or
  BBL/Other importer (`src/libslic3r/Model.cpp:522-558`,
  `src/libslic3r/Format/3mf.cpp:319-378`).
- `src/libslic3r/Format/bbs_3mf.cpp:2790-2810`: a foreign
  `Metadata/project_settings.config` is read non-fatally; malformed foreign
  JSON does not reject the model.
- `src/OrcaSlicer.cpp:1759-1926`: the saved-project configuration branch is
  entered only when the root metadata marks the 3MF as Bambu/Orca family
  (`!is_bbl_3mf` takes the plain-model branch at `:1924-1980`, which grounds
  the objects and keeps `need_arrange = true`). The loaded CLI preset files
  supply the effective print configuration, including `layer_height` and
  `wall_loops`, even when the foreign archive carries `layer_height` or an
  unknown key and when that JSON is malformed.
- `src/OrcaSlicer.cpp:4039-4056,6423,8081`: the plain model is arranged as
  requested (`--arrange 1` forces it, default is non-BBL arrange) and the
  sliced `--export-3mf` archive, G-code, and `result.json` are written.

## Ares destination

`crates/ares-core/src/profiles/entry/cli_presets.rs::is_plain_model_3mf`
currently treats any `Metadata/project_settings.config` as an embedded saved
configuration, so foreign non-BBL inputs with only that member fail the
`crates/ares-cli/src/export_3mf/plain.rs` plain-model guard with
`unsupported 3MF export option --slice` (exit 254). For a non-BBL input the
foreign project settings do not make it a saved project; only a BBL-family
embedded configuration or `Metadata/model_settings.config`/plates does. Ares
must keep the saved-project guard for `is_saved_project_input`, but route the
foreign non-BBL archive through the plain sliced-3MF export path with the
loaded presets and the same arrange rules.

## Included and deferred

Included: byte equality of every archive member and the normalized
`result.json` for the six foreign fixtures
(`other-empty`, `other-nonempty`, `other-unknown-project-config`,
`prusa-empty`, `prusa-nonempty`, `malformed-project-config`) with Arachne
presets and `--slice 0 --export-3mf`, both with the default arrange mode and
with `--arrange 1 --min-save`, plus one foreign archive together with an STL.
Deferred: foreign archives with `Metadata/model_settings.config`/published
plates (saved-project route), BBL-family plain archives with embedded config,
and multi-input foreign lists without a loaded preset selection.
