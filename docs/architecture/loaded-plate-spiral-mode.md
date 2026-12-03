# Loaded plate spiral mode

A saved plate can override the project’s spiral vase setting with `spiral_mode=true` or `spiral_mode=false` in `Metadata/model_settings.config`. A plate without the key inherits the project’s setting. In OrcaSlicer v2.5.0 at `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`, `src/slic3r/GUI/PartPlate.cpp:423–438` distinguishes a plate override from the project fallback. The setter at `:575–592` erases the key when inheriting and stores an explicit boolean for an override. The loader applies the saved plate config at `:8552`.

`src/libslic3r/Format/bbs_3mf.cpp:380` names the plate key `spiral_mode`. The importer parses the saved boolean at `:4663–4666`. The writer emits the key and its boolean value when the plate config contains it at `:8485–8487`.

Ares applies the plate override at `crates/ares-core/src/project/plate_config.rs:141–145`. The shared scene writer at `crates/ares-core/src/project/export/scene.rs:285` currently selects `spiral_vase_mode`, which drops `spiral_mode` during project save. The writer must preserve the canonical plate key and its explicit value. When it is absent, the saved plate continues to inherit the project setting. The web session uses the shared writer through `crates/ares-core/src/plater/save.rs:25–35`, so a saved and reopened plate should retain the same vase mode as the original.

The round-trip witness uses the K1 vase fixture with project `spiral_mode=0`. Check both explicit boolean values and an absent key. For `true`, the original and reopened slice must report `spiral_mode=1` and retain the continuous rising extrusion moves. For `false` and the absent-key control, both slices must report `spiral_mode=0`. Inspect the saved plate metadata to distinguish explicit `false` from inheritance.
