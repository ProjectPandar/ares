# ARD — pre-1.5.9 3MF headless `regenerate_thumbnails` member-drop

Source-cited Rust rewrite slice of OrcaSlicer v2.5.0 (`40ecc66f7`).

## 1. Upstream boundary

- **Trigger (`OrcaSlicer.cpp:1780-1788`)**: for BambuStudio/OrcaSlicer 3MFs (`is_bbl_3mf`), when `(file_version < Semver(1, 5, 9)) && !config.empty()` (evaluated against the embedded `Metadata/project_settings.config` before CLI defaults are seeded), Native sets `regenerate_thumbnails = true` alongside `translate_old = true`.
- **Export consumption (`OrcaSlicer.cpp:7380-7503`, `bbs_3mf.cpp:6530-6634,7072-7118,8450-8540`)**:
  - In `--export-3mf` (unsliced, `--slice 0`, and `--slice N`), `regenerate_thumbnails` skips copying and clears `thumbnail_file`, `no_light_thumbnail_file`, `top_file`, and `pick_file` for **every plate** in `plate_data_list` (including skipped plates on `--slice N`).
  - Without an OpenGL context (headless CLI), `OrcaSlicer.cpp:7504-7920` cannot render new thumbnails, so the exported 3MF omits all `Metadata/plate_{n}.png`, `plate_{n}_small.png`, `plate_no_light_{n}.png`, `top_{n}.png`, and `pick_{n}.png` members, omits the 4 plate preview tags (`thumbnail_file`, `thumbnail_no_light_file`, `top_file`, `pick_file`) in `Metadata/model_settings.config`, and drops plate-derived cover relationships in `_rels/.rels`.
  - Auxiliary thumbnails (`Auxiliaries/.thumbnails/thumbnail_3mf.png`, `thumbnail_middle.png`, `thumbnail_small.png`) remain preserved in the archive; on all-plate exports (`unsliced`, `--slice 0`), `_rels/.rels` keeps only the auxiliary cover relationships (`bbs_3mf.cpp:7072-7100`), while on single-plate exports (`--slice N`), `_rels/.rels` drops all cover relationships because no plate thumbnail was written (`bbs_3mf.cpp:7102-7117`).

## 2. Ares destination boundary

- `crates/ares-core/src/project/domain/profile_input/recenter/old_grid.rs` (and `recenter.rs`): expose the existing pre-1.5.9 non-empty embedded-config predicate (`should_translate_old`) so `translate_old` and `regenerate_thumbnails` share one source of truth.
- `crates/ares-core/src/project/export/saved_assets/images.rs`: add `pub regenerate_thumbnails: bool` to `ImageChanges`; when `true`, `PlateImages::keep` clears all plate previews (`plates: Vec::new(), primary: false, encoded: false`), preserving `selected` for `is_one_plate()`.
- `crates/ares-core/src/project/export/saved_presets.rs`, `crates/ares-core/src/project/export/sliced.rs`, and `crates/ares-core/src/project/export/sliced/selection.rs`: set `regenerate_thumbnails` on `ImageChanges` from the loaded archive's `is_bbl_family_3mf()` + pre-seed `embedded_raw()` + `preset_file_version < 1.5.9`.

## 3. Included vs deferred

- **Included**: headless CLI `--export-3mf` member-drop for unsliced, `--slice 0`, and `--slice N` across single-plate and multi-plate pre-1.5.9 saved 3MFs (with and without `Auxiliaries/.thumbnails/*`, plus `>= 1.5.9` and empty-config controls).
- **Deferred**: OpenGL thumbnail rendering (`OrcaSlicer.cpp:7504-7920`), GUI/browser export paths, and `crates/ares-cli/src/export_3mf/saved.rs` (not touched).

## 4. Non-negotiable decisions

1. **Single version+config gate**: `regenerate_thumbnails` reuses the exact pre-seed `(file_version < 1.5.9) && !raw.is_empty()` predicate from `old_grid.rs`.
2. **E2E Native parity first**: RED tests compare full exported 3MF member lists, `_rels/.rels`, `Metadata/model_settings.config`, and binary digests against Native in both `official` and `seeded` lanes before applying the fix.
3. **File hygiene**: every touched `.rs` file stays `<= 400` LOC with zero `#[allow]` or `#[expect]`.
