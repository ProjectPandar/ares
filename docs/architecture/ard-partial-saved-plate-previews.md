# ARD: Partial Saved Plate Previews on CLI 3MF Export

## Upstream Boundary

- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:2124-2127` — extracts every `Metadata/*.png` archive member into the temporary backup directory.
- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:2452-2462,4714-4729` — loads each plate's four preview paths (`thumbnail_file`, `thumbnail_no_light_file`, `top_file`, `pick_file`) independently from `Metadata/model_settings.config` (last value wins; empty means unset; no requirement that all four exist or share a plate index).
- `OrcaSlicer/src/OrcaSlicer.cpp:5346-5373` — clears all four loaded preview paths on every sliced plate when `--arrange` or filament color changes apply.
- `OrcaSlicer/src/OrcaSlicer.cpp:7380-7578,7876-7930` — copies each plate's four preview paths independently (dropping primary when `oriented_or_arranged`, clearing all four when `regenerate_thumbnails`). Any missing or nonexistent preview on a sliced plate sets `need_regenerate_*`, enters the OpenGL branch (which skips rendering on headless CLI), and skips the `:7876-7930` `else` branch: primary PNGs are copied verbatim without `_small.png` regeneration, and non-selected plates keep their loaded previews. Only when every sliced plate has all four existing preview files does `:7876-7930` clear non-selected plates and decode/re-encode primary + `_small.png` companions.
- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:6530-6634` — writes encoded primary + `_small.png` first, then copies each remaining preview whose file exists on disk.
- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:7072-7118` — emits `_rels/.rels` `rel-2`/`rel-4` only when the cover plate's primary image was written, and `rel-5` only when its `_small.png` companion was written (or when an auxiliary cover is present on an all-plate export).
- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:8542-8564` — in `Metadata/model_settings.config`, emits `thumbnail_file` only when the primary thumbnail is valid or exists on disk, whereas `thumbnail_no_light_file`, `top_file`, and `pick_file` are emitted whenever their path string is non-empty.

## Ares Destination Boundary

- `crates/ares-core/src/project/export/saved_assets.rs` — loads each plate's four preview metadata keys independently into `[PreviewSlot; 4]` (recording whether each metadata key was non-empty and its optional archive bytes) instead of rejecting partial sets with `deferred("incomplete saved plate previews")`.
- `crates/ares-core/src/project/export/saved_assets/images.rs` — represents `PlatePreviews.files` as `[PreviewSlot; 4]`; requires all four slots to hold bytes (`is_complete()`) on every sliced plate for `encoded` (`:7876-7930`); gates `cover()` on `files[0].bytes.is_some()`; emits slot-0 XML only when `primary && bytes.is_some()` and slots 1..4 XML when `recorded`; writes only slots with `bytes.is_some()`.

## Included vs Deferred

- **Included**: single-plate and multi-plate partial saved preview sets (0–3 of 4 PNGs, with matching or dangling XML tags) across unsliced `--export-3mf`, `--slice 0 --export-3mf`, `--slice N --export-3mf`, `--orient 1`, `--arrange 1`, and pre-1.5.9 `regenerate_thumbnails`.
- **Deferred**: OpenGL thumbnail rendering when an OpenGL context is available (`OrcaSlicer.cpp:7580-7871`).
