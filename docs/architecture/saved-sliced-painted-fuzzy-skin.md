# Saved Sliced 3MF Export: Fuzzy-Skin Painted Meshes

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:7763-7798`: `_add_model_file_to_archive` serializes triangle face-painting attributes identically for unsliced and sliced 3MF exports in fixed order: `paint_supports` (`:7763-7770`), `paint_seam` (`:7772-7779`), `paint_color` (`:7781-7788`), and `paint_fuzzy_skin` (`:7790-7797`).
- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:7371-7396`: shared mesh resource deduplication includes `fuzzy_skin_facets` so identically painted volumes share one `.model` resource while differently painted volumes allocate distinct resources.
- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:7800-7812`: texture displacement paint attributes (`paint_texture_*`) remain deferred on both unsliced and sliced routes.

## Ares Destination Boundary

- `crates/ares-core/src/project/export/saved_inspection.rs` and `crates/ares-core/src/project/export/saved.rs`:
  - Unify the unsliced and sliced admitted triangle-painting attribute list (`ADMITTED`) to admit `paint_color`, `paint_seam`, `paint_fuzzy_skin`, and `paint_supports` on both routes, since `project_slice/region_slices/painted/fuzzy.rs`, `project/export/geometry/saved_part.rs`, and `project/export/xml/mesh_model.rs` already slice and re-emit `paint_fuzzy_skin`.
  - Keep unknown/texture `paint_*` attributes refused on both routes.

## Included and Deferred Behavior

- **Included**: Sliced saved 3MF export of fuzzy-skin painted meshes (`paint_fuzzy_skin`, including shared/differing/multipart meshes, combinations with `paint_color` and `paint_supports`, modifiers/negative volumes/support blockers, multiple instances, and `Metadata/custom_gcode_per_layer.xml`).
- **Deferred**: Texture displacement paint (`paint_texture_*`, `bbs_3mf.cpp:7800-7812`).
