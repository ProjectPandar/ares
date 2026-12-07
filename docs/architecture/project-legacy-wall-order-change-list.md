# Project legacy wall order: preserve the derived infill order on refresh

## Upstream

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`):

- `_BBS_3MF_Importer::_extract_project_config_from_archive` reads
  `Metadata/project_settings.config` with `ConfigBase::load_from_json`
  (`src/libslic3r/Format/bbs_3mf.cpp:2791–2810`). The loader recognizes the
  `name` key with `ascii_iequals`, but compares its value to `project_settings`
  exactly (`src/libslic3r/Config.cpp:948–951`).
- The legacy scalar `wall_infill_order` values `infill/inner wall/outer wall`
  and `infill/outer wall/inner wall` derive `is_infill_first`
  (`Config.cpp:996–1005,1072–1075`). When the name matches, the loader also
  records that key in the process column (index 0) of
  `different_settings_to_system`, without duplicating it. If the list is
  empty, the loader creates one column each for the process, the filaments,
  and the machine (`Config.cpp:1077–1147`).
- A nonempty change list makes the CLI refresh unlisted settings from system
  presets while retaining listed changes (`src/OrcaSlicer.cpp:2775–2779,
  3164–3195`). Omitting the new key can therefore alter both the exported
  change list and the sliced moves.

## Ares boundary

Apply the project-only addition at `crates/ares-core/src/project/load/settings.rs`
when normalizing the embedded settings, before retained preset refresh.
Use the authored metadata and the same legacy infill-order recognition as
`crates/ares-core/src/project/raw_settings.rs`. Append to the already decoded
process column and keep other columns intact. Do not rerun this step for an
explicit preset or later caller overrides. This does not fold ordinary
option keys, change embedded preset installation, or port adjacent legacy
support-type or wall-sequence change-list edits.

## Verification

Slice a synthetic single-plate project through both CLIs and compare the
whole G-code except the generated-by banner, plus the result JSON with
only the existing elapsed-time normalization. The sources differ only in
the selected project settings: lowercase `name` and mixed-case `NaMe`
with the legacy order must record the same change; `name: "Project_Settings"`
and a canonical name without the legacy order must not. The control with a
nonmatching value still derives the infill-first option. Exercise these
inputs with both OrcaSlicer reference builds.
