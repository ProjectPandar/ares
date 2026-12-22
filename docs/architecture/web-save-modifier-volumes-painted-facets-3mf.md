# Modifier and support volumes with painted facets in Save Project 3MF

## Boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`). File > Save Project (`Plater::save_project`, `src/slic3r/GUI/Plater.cpp:16308-16344`) requests `SaveStrategy::SplitModel | SaveStrategy::ShareMesh` (`:16323`), composes `full_config_secure` (`:20493`), and calls `S::store_bbs_3mf` (`:20706`). `_BBS_3MF_Exporter::save_model_to_file` (`src/libslic3r/Format/bbs_3mf.cpp:6318-6361`) reads the strategy flags (`:6330-6334`); `_save_model_to_file` (`:6418`) calls `_add_model_file_to_archive` (`:6685`, defined at `:7159`) and `_add_model_config_file_to_archive` (`:6834`, defined at `:8296`).

The Ares writer for Save Project is `crates/ares-core/src/project/export/scene.rs`: `PlaterSession::save_project` (`crates/ares-core/src/plater/save.rs:35`) calls `write_plater_project` (`scene::write`), and the public `export_project_3mf` (`scene.rs:36-38`) uses the same writer. The CLI `--export-3mf` route for saved projects takes the separate saved writer (`project/export/saved_presets.rs`, `project/export/geometry/saved_part.rs`).

## Upstream output

### Volumes and per-volume configuration

Every loaded `ModelVolume` is emitted as one component of its object (`_add_object_components_to_stream`, `bbs_3mf.cpp:7530-7564`) and one `<part>` record in `Metadata/model_settings.config` (`_add_model_config_file_to_archive`, `:8328-8429`):

- The part `subtype` is `ModelVolume::type_to_string(volume->type())`, except that a precise-seam volume stores `PARAMETER_MODIFIER` as the base type (`bbs_3mf.cpp:8343-8344`) and writes its seam type in the `precise_seam_type` metadata (`:8345-8347`). The five plain type strings are `normal_part`, `negative_part`, `modifier_part`, `support_enforcer` and `support_blocker` (`src/libslic3r/Model.cpp:2910-2958`; `ModelVolumeType` at `Model.hpp:355-370`).
- The part matrix is `volume->get_matrix() * volume->source.transform.get_matrix()` (`bbs_3mf.cpp:8362-8372`), followed by the volume source filename/object/volume indices, offsets and unit flags when present (`:8374-8393`), and the mesh repair statistics (`:8415-8424`).
- Each volume's own config keys are emitted at `:8396-8402`: `volume->config.keys()` walks the sorted `DynamicConfig` map (`src/libslic3r/Config.cpp:1923-1931`), each value is re-serialized by `ConfigBase::opt_serialize` (`Config.cpp:570-575`), and every key of a precise-seam volume is prefixed `precise_seam_config:` (`bbs_3mf.cpp:430, :8398-8399`). Values are XML-escaped, including active keys (`:8401-8402`).
- Object-level config keys use the same sorted, typed loop (`:8324-8326`).

### Painted triangle facets

`_add_mesh_to_object_stream` (`bbs_3mf.cpp:7593`) iterates each volume's triangles (`:7748-7811`) and emits the painting attributes in this order: `paint_supports` (`:7763-7770`), `paint_seam` (`:7772-7779`), `paint_color` (`:7781-7788`), `paint_fuzzy_skin` (`:7790-7797`), then the optional texture-displacement attributes (`:7799-7811`). The attribute names are the constants at `:355-363`. The nibble encoding comes from `FacetsAnnotation::get_triangle_as_string` (`src/libslic3r/Model.cpp:4112-4134`).

On load the importer retains the four attribute strings per triangle (`bbs_3mf.cpp:4040-4043`) and restores them onto each volume's supported, seam, MMU-segmentation and fuzzy-skin facet sets (`:5378-5401`).

## Ares gap

`scene::write` currently refuses every non-ordinary volume type (`crates/ares-core/src/project/export/scene.rs:94-104`: negative volumes, parameter modifiers, support enforcers, support blockers) and refuses any volume with supported, seam or fuzzy-skin facets (`:105-117`). Its `geometry::model_part` helper (`project/export/geometry/saved_part.rs:71-105`) already copies `paint_color` and `paint_supports`, but leaves `paint_seam` and `paint_fuzzy_skin` empty. `scene::retain_part_settings` (`scene.rs:187-206`) copies the loaded single-volume option strings from `model_settings.config` instead of re-serializing the typed `volume.region_overrides()`, and does not apply the precise-seam key prefix.

The pieces already exist below the refusal:

- The loader parses all four paint attributes into each volume's mesh (`project/load/mesh_prepare.rs:66-93`) and parses each part's option metadata into typed `RegionOptionOverrides` (`options/model_config_deserialize.rs:27-96`, `project/model_settings/part_metadata.rs:53-97`).
- The XML writer already emits the four paint attributes in upstream order (`export/xml/mesh_model.rs:66-82`) and writes `subtype`, `precise_seam_type`, matrix, source metadata, config metadata and mesh statistics (`export/xml.rs:135-172`).
- The saved CLI route already admits these volume types, typed per-volume options and all four paint kinds (`project/export/geometry/saved_part.rs:21-68`); it does not use `scene.rs`.

## Included

- `scene::write` admits all five `ProjectVolumeType` values. The cut-specific negative-volume exception in the scene writer is subsumed by this admission; cut information itself keeps its existing refusal.
- `scene::write` emits the four painted facet sets from every volume. `geometry::model_part` carries `paint_seam` and `paint_fuzzy_skin` from the volume mesh (joining `paint_color` and `paint_supports`), and the scene writer no longer refuses painted facets.
- Per-volume config in the scene writer is emitted from `volume.region_overrides().serialized_options()` in sorted key order with typed re-serialization, prefixing every key with `precise_seam_config:` when `volume.precise_seam().is_some()`. The explicit separate `extruder` append is removed because the typed map includes the volume's `extruder` when the loader retained it.
- Existing scene behavior for object/part names, matrices, source provenance (basename, indices, offsets, unit flags), mesh statistics, object metadata, plates, instances and model metadata is unchanged.
- The CLI `--export-3mf` saved route remains unchanged and is covered against Native for the same shapes.

## Deferred

- Layer config ranges (`scene.rs` keeps refusing `layer_config_ranges`; no writer).
- Brim ear points (`scene.rs` keeps refusing `brim_points`; no writer).
- Emboss/parametric shapes (`has_parametric_shape` keeps refusing; no shape/text XML payload writer).
- Cut families (`unsupported_cut_information` keeps refusing; the existing planar cut round-trip behavior is unchanged).
- Texture-displacement paint (`paint_texture_0..7`): the loader has no facet storage for these attributes, so they remain outside this slice.
- Cross-object shared-mesh reuse in the scene writer (`ShareMesh` pointer reuse is already documented as a separate deferred web-save item; the measured shapes carry independent volume resources).

## Public verification

The tests use a synthetic project built from tracked inputs, carrying one ordinary part plus a modifier, negative volume, support enforcer and support blocker, per-volume config keys (including a non-canonical spelling and comma/percent values), and triangles painted with all four of `paint_supports`, `paint_seam`, `paint_color` and `paint_fuzzy_skin`.

- **CLI `--export-3mf`**: run Native and Ares with `--arrange 0 --export-3mf` and compare the complete archive with the existing archive rule (`3D/Objects/*.model` and `model_settings.config` object records unordered; every other member strict) in both lanes.
- **Scene / web Save**: save through `PlaterSession::save_project` and through the browser File > Save Project; compare against Native in both lanes using the existing Native re-export comparison (`comparedMembers`), then reopen the saved download and verify the scene and a save-reload-slice round-trip slice identically to Native.
- **Failing first**: on the base tree the scene save refuses with the existing `negative volumes` / `painted facets` error and no download is produced; after the fix the archive matches Native and the reopened slice matches.
