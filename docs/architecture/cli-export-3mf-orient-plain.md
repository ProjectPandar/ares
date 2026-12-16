# Unsliced plain 3MF export `--orient 1`

## Scope

Support `--orient 1` on the unsliced `--export-3mf` route for unsaved/plain
3MF archives that reach the plain branch in `saved_presets.rs` (no saved-project
handoff). These commands have one non-STL input, no `--slice`, and no presets
or output directory. The CLI already classifies them as `orient_saved`
(`crates/ares-cli/src/export_3mf.rs:49`), admits them at the unsupported-option
check (`:87-91`), and forwards the flag (`:240`). The plain branch in
`crates/ares-core/src/project/export/saved_presets.rs:132-134` currently
refuses `--orient` before loading.

The admitted inputs include single-object plain files with and without embedded
settings or root metadata (including BBL-family metadata), multi-instance and
component files, and BBL-family repeated build-item/component inputs already
admitted by the base loader (`geometry/load.rs:168-185` and
`plain_loaded_object` at `:29-51`). Build-item and component admission stays
unchanged by this slice.

Preserved behavior:

- The plain-branch `--arrange` refusal at `saved_presets.rs:135-137` is
  unchanged.
- The plain `--convert-unit` refusal at
  `crates/ares-cli/src/export_3mf.rs:85` is unchanged.
- Saved-project admission in `saved_presets/orient.rs` (`orient_supported` at
  `:19`, `arrange_supported` at `:40`) is untouched.
- `--orient` values other than 1, and STL inputs, stay unchanged.

## Upstream behavior

References are OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).
Plain 3MF loading splits non-BBL multi-instance objects at
`bbs_3mf.cpp:2140-2185`, builds object data at `:2250-2362`, and folds a sole
volume's offset into the instance at `:2337-2358`. BBL-family metadata is
recognized at `:4172-4188`, and first BBL-family files clear `need_arrange` at
`OrcaSlicer.cpp:1768`.

`--orient 1` records per-object orientation demand at
`OrcaSlicer.cpp:4973-5001`. Orientation runs on every loaded object before
arrangement (`OrcaSlicer.cpp:5270-5288`): `orientation::orient(ModelObject*)`
(`Orient.cpp:625-636`) scores the object mesh (`Model.cpp:1675-1701`), rotates
and recenters volumes (`Model.cpp:1967-1976`), and ensures bed contact
(`Model.cpp:1896-1921`). Arrangement is the later block
(`OrcaSlicer.cpp:5619-6094`), followed by final bed placement at `:6275-6281`.
Upstream does not restrict plain unsaved orientation to one plate, one object,
or one filament.

## Ares boundary

- `crates/ares-core/src/project/export/saved_presets.rs:132-134` is the only
  plain-branch `--orient` refusal. Remove it, adjust the adjacent comment, and
  pass the orient bit into `geometry::load` at `:142`.
- `crates/ares-core/src/project/export/geometry/load.rs:53-59` and `:119-125`
  currently take the rotation, arrange, and y-align flags. Group those flags
  with `orient` in `PlainLoadOptions`, re-exported from
  `crates/ares-core/src/project/export/geometry.rs:208`, and pass it through
  the `load` to `plain` call at `:71-77`. The `.stl` early return at `:60-67`
  is unchanged.
- In `plain`, after the multi-instance split at `:236-253` and before
  `fresh_volumes` at `:254` and arrangement at `:255-263`, invoke the existing
  `plater::apply_cli_orientation(&mut project, None)?`
  (`crates/ares-core/src/plater/auto_orient/project.rs:49-62`) when orient is
  requested. The call applies to every admitted input before fresh-volume
  placement and arrangement; BBL-family inputs skip the split block but still
  run orientation before their retained instances are emitted.
- No archive-writer change is needed. The existing unsliced writer's output
  passes the repository's `compare_archive_members` rule against Native:
  ordered members match exactly, with the existing complete-object-record
  ordering rule for `Metadata/model_settings.config`
  (`export_3mf_model_settings.rs:3`).

## Inputs and comparison

The parity set is the existing tracked fixtures under
`tests/parity/export-stl-plain-raw/` (4 files) and
`tests/parity/three-mf-geometry-import/` (34 files): 38 rows total, all admitted
by the current loader. Those fixtures are third-party plain 3MF files and are
used unchanged; Native runs as the runtime oracle on the same bytes because
plain 3MF has no Native project-save writer. Each row runs in both official and
seeded modes as `--orient 1 --export-3mf export.3mf <input>`, comparing exit
status, output presence, and ordered archive members through
`compare_archive_members`. The comparator applies the complete-object-record
ordering rule for `Metadata/model_settings.config`
(`export_3mf_model_settings.rs:3`).

Controls remain the existing no-orient plain export coverage; plain
`--arrange 1` and `--convert-unit` stay separate refusals.
