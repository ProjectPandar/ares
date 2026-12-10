# Save Project keeps the opened file's model metadata

Citations refer to OrcaSlicer 2.5.0 (`40ecc66f7`).

## Problem

When the GUI opens a 3MF project, it keeps every `<metadata>` item of the file's models. Save
Project writes those items back into `3D/3dmodel.model`, except the keys it overwrites. The
browser's Save Project writes a fixed list instead, so it drops:
- the opened file's own `OrcaSlicer` tag;
- every other loaded item, such as the cover paths.

`tests/parity/master-extruder-id/stock-right-only.3mf` shows the gap:
- The file was saved by 2.4.2, and its `_rels/.rels` names `/Metadata/plate_1.png` and
  `/Metadata/plate_1_small.png` as cover thumbnails.
- The GUI-route save writes `<metadata name="OrcaSlicer">2.4.2</metadata>`, `Thumbnail_Middle`
  and `Thumbnail_Small`.
- The browser writes none of these three.

In the Official and Seeded lanes, `3D/3dmodel.model` is the only member that differs.

## Upstream behavior

### What the loader stores

`_BBS_3MF_Importer::_handle_end_metadata` (bbs_3mf.cpp:4160-4261) runs for every model file it
parses. The sub-models are parsed first (1881-1905) and the root model last (1945-1950).

- **Every item is stored.** For any item with a non-empty name, the text goes into
  `model_info.metadata_items[name]` (4256-4258). A later item with the same name replaces an
  earlier one. The parser has already unescaped the text, and `xml_unescape` (utils.cpp:1686-1720)
  unescapes `&lt;`, `&gt;` and `&amp;` once more.
- **Some names are also read into fields.** This is in addition to the map, not instead of it:

  | Name | Field |
  |---|---|
  | `Title` | `model_info.model_name` |
  | `Origin` | `model_info.origin` |
  | `DesignerCover` | `model_info.cover_file` |
  | `Description` | `model_info.description` |
  | `License` | `model_info.license` |
  | `Copyright` or `CopyRight` | `model_info.copyright` |
  | `Designer` | `m_designer`, which becomes `design_info->Designer` when non-empty (1952-1956) |
  | `model_id` | the project's model id (1972-1976) |
  | `Region` | the project's country code (1972-1976) |
  | `Application`, `OrcaSlicer`, `BambuStudio:3mfVersion` | the file's version |

  The dates are skipped.
- **Cover paths are added after parsing.** `model_info.load` copies the map (Model.hpp:1679-1687).
  Then the cover-thumbnail paths from the root `_rels/.rels` (`_handle_start_relationship`,
  5150-5167) are added as `Thumbnail_Small` and `Thumbnail_Middle`, unless the map already has
  them (`emplace`, 1967-1970).

### The GUI keeps it

Opening a project with its config copies `model_info` and `design_info` into the plater's model
(Plater.cpp:9488-9496). Import-geometry-only does not.

### What the writer overwrites

`_add_model_file_to_archive` writes the root model's metadata (bbs_3mf.cpp:7224-7314):

1. **Seed.** `metadata_item_map` starts as a copy of `model_info.metadata_items` (7234-7239).
2. **Design keys.** `Title`, `Origin`, `Designer`, `DesignerCover`, `Description`, `Copyright`
   and `License` are set to `xml_escape` of the matching field: the loaded value, or empty
   (7241-7248). `DesignerUserId` is set to empty (7244). Saving does not set a designer
   (Plater.cpp:20683-20709).
3. **Model id.** When there is a model id, `model_id` and `Region` are set to the loaded values
   (7251-7254).
4. **Fixed keys.** `CreationDate` and `ModificationDate` are set to empty (7257-7258).
   `Application` becomes `BambuStudio-<version>` (7276). `BambuStudio:3mfVersion` becomes the
   current 3MF version (7283).
5. **Write.** The map is written in key order, with `xml_escape` applied to each value (7302-7313).
   - Right after `Application`, a fresh `OrcaSlicer` line with the running version is written.
     So a loaded `OrcaSlicer` tag appears twice: the fresh value after `Application`, and the
     loaded value at its own sorted position.
   - The design keys are escaped twice in total: once when they are set and once when they are
     written.

Sub-model files are written without the seed (7235).

## Ares boundary

- **Load: the GUI's open path and the CLI load.** The opened file's items are kept on
  `ProjectDocuments` as `model_metadata`, an ordered name-to-value map:
  - `project/load.rs` (CLI load) builds it;
  - `project/load/archive.rs` (`import_archive`, the plater open) builds it when the 3MF is opened
    as a project;
  - for an import as geometry, and for every non-3MF input, it stays empty, which is what a model
    without `model_info` gives.

  The map takes the sub-models' items and then the root's, so a later item replaces an earlier
  one, and then adds the cover paths from the root relationships unless the map already has them.
  `ModelGraph::model_info` (`project/load/graph.rs`) builds it.
- **Write: `project/export/xml.rs` `main_model`.** It takes this map, in place of the single
  loaded `OrcaSlicer` version, and writes it as steps 1-5 above. The new
  `project/export/xml/metadata.rs` holds that code.
  - The plater save (`project/export/scene.rs`) passes the opened map.
  - Without loaded items the output is byte-identical to today's fixed list: the fixed keys sort
    into today's order.

## Included

- Every loaded model metadata item, kept through Save Project.
- The overwritten keys, with the upstream values and escaping.
- The cover paths taken from the root relationships.

## Deferred

- **Other export paths.** The CLI and the sliced and saved-preset exports (`export.rs`,
  `sliced.rs`, `saved_presets.rs`, `stl.rs`) still pass only the loaded `OrcaSlicer` tag. Native's
  CLI export seeds the same map, so this needs its own premise, Native first, in those lanes.
- **A file that stores both `Copyright` and `CopyRight`.** Upstream takes whichever is parsed
  later; Ares takes `Copyright`. No fixture has `CopyRight`.
- **MakerLab and `md_name` items.** Only the CLI sets these (OrcaSlicer.cpp:8065-8074); the GUI
  never does.
- **Published 3MF metadata** (Plater.cpp:9126-9240) and minimal-published saves (7264-7273).
  The browser opens neither.
- **The remaining H2C saved-project families:**
  - shared meshes;
  - plate thumbnails (rendered by OpenGL in the GUI);
  - object file numbering, whose GUI basis must be established first (`UseLoadedId`,
    OrcaSlicer.cpp:8400).

## Failure modes and how each is ruled out

1. **An item is dropped or duplicated.** The whole `3D/3dmodel.model` member is compared, after a
   Native re-export, with the GUI-route save in both lanes.
2. **The order is wrong.** Key order is part of the compared member. The fresh `OrcaSlicer` line
   follows `Application`.
3. **Fresh projects change.** Every existing Save Project and sliced 3MF test still runs. With no
   loaded items, the fixed keys write today's bytes.
4. **An overwritten key keeps its loaded value.** The witness's dates, user id, `Application` and
   `BambuStudio:3mfVersion` are compared with the GUI-route save, whose file has older values for
   `Application` and the version tags.
5. **The cover paths come from the wrong place.** The witness has no `Thumbnail_*` item; its covers
   exist only as relationships.

## Test

In `web/e2e/saveProject.spec.ts`, using `expectGuiSave`:

1. The browser opens `master-extruder-id/stock-right-only` with the Bambu Lab printers installed
   and saves it.
2. Basis checks: the stored `OrcaSlicer` tag is 2.4.2, and the root relationships name both
   cover paths.
3. Every member of the Native re-export, in both lanes, must equal the GUI-route reference.
