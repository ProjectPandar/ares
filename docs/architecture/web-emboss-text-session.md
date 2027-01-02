# Emboss text volumes in the plater session (slice B)

Slice A supplies `ares_core::emboss::{EmbossFont, text_shape, shape_to_mesh}`. This slice
puts the resulting text mesh into the plater model with the same lifecycle as the original
Emboss/SVG job (`slic3r/GUI/Jobs/EmbossJob.cpp`, `slic3r/GUI/Gizmos/GLGizmoEmboss.cpp`).

## Upstream behavior

- Menu entries: `Add text` / `Add negative text` / `Add text modifier`
  (`GUI_Factories.cpp:391-393`, `append_menu_item_add_text` `:735-787`); `Edit text` is enabled
  for one selected text volume (`:1610-1622`). `GLGizmoEmboss::create_volume`
  (`GLGizmoEmboss.cpp:371-391`) creates either a new object (no hit/selection) or a volume in
  the hit object through `EmbossJob.cpp:601-648,1543-1638`.
- `DataBase::write` (`EmbossJob.cpp:294-310`) sets `volume.name = volume_name` (text with
  `\n` replaced by a space), stores `emboss_shape` and `text_configuration`, and clears
  `fix_3mf_tr`. `TextConfiguration.hpp:21-110` and `EmbossShape.hpp:21-145` hold the stored
  fields; `EmbossShape.hpp:82-87` documents the baked-transform correction
  `stored_transform * fix_3mf_tr = transform_before_store`.
- Create object (`EmbossJob.cpp:1063-1180`, `CreateObjectJob`): mesh is centered by
  `ModelObject::add_volume` (`Model.cpp:1389-1413,2806-2827`), the volume transform gets the
  bbox centre, the instance is placed at the bed point (or bed centre when outside the bed) with
  z = depth/2 minus the mesh centre, then `ensure_on_bed()` grounds it. Object and volume
  configs get `extruder = 1`.
- Create volume (`EmbossJob.cpp:1082-1176`): raw mesh stays in the volume frame; with no
  explicit transform it sits at `inverse(instance.linear) * T(0, -instance_height/2 -
  mesh_height/2, mesh_depth/2 - instance_depth/2)`. `MODEL_PART` raises (`is_outside = true`),
  `NEGATIVE_VOLUME` and `PARAMETER_MODIFIER` engrave (`is_outside = false`;
  `EmbossJob.cpp:350-355`). The added volume gets `extruder = 0` ("as the object",
  `:1142`); only a new object gets `extruder = 1` at the object and its volume (`:394`, `:397`).
  `MODEL_PART` first calls `ensure_on_bed(false)`, then `reorder_volumes_and_get_selection`
  (`GUI_ObjectList.cpp:7198-7213`) stably sorts volumes by `ModelVolumeType` order
  (`Model.cpp:1527`) and calls `changed_object` (`ensure_on_bed(true)`, `Model.cpp:1909-1932`).
  `add_text_volume` returns the volume index after the sort.
- Update (`EmbossJob.cpp:341-415,1080-1100,1190-1200`): empty (all ` `, `\n`, `\t`, `\r`)
  text does not update the mesh; otherwise replace the mesh (keeping support, seam, colour and
  fuzzy-skin painting; `:456-459`), keep/update the volume name and metadata, clear
  `fix_3mf_tr`; if it was set first apply `volume.transform * fix_3mf_tr^-1` so the stored
  placement is kept; then `changed_object` (`ensure_on_bed(true)`).
- Close (`GLGizmoEmboss.cpp:1438-1485`): if the edited text is empty, remove the whole object
  when the text volume is the only model part (`Model.cpp:2141-2158`; modifiers and negative
  parts do not count); otherwise use the general `delete_volume(object, volume)`
  (`GUI_ObjectList.cpp:3037-3105`). It refuses the last solid part with "Deleting the last solid
  part is not allowed.", refuses a part/negative volume of a cut object with the
  `del_from_cut_object` question, moves the last remaining volume's settings to the object and
  clears them on the volume, folds the remaining volume transform into the instances
  (`Model.cpp:1470-1495`), then notifies the plates and calls `changed_object`.
- Object position: the bed is the current plate's printable-area polygon with coordinates
  truncated to whole millimetres; a point outside it falls back to the polygon's centroid
  (`EmbossJob.cpp:348-358`, `3DBed.cpp:314-336`).
- An out-of-range painting (a source triangle beyond the new mesh) ignores the whole painting
  when slicing (`TriangleSelector.cpp:1822-1827`); saving writes only triangles that exist.
- `emboss_shape`/`text_configuration` are already parsed and written by
  `project/model_settings/parametric.rs` and `project/export/xml/parametric.rs`; the 3MF stores
  font metadata only (`bbs_3mf.cpp:4299-4360,8414-8425`), never font bytes (see the slice A
  document for the browser font registry/IndexedDB rule).
- Undo/redo uses the existing `PlaterSnapshot` model snapshot; registered fonts and their glyph
  caches are runtime resources and are not part of the model snapshot.

## Ares API

`crates/ares-core/src/plater/emboss_text.rs` (exported from `ares_core::plater`):

- `TextVolumeSettings { text, style: EmbossStyle, depth: f64 }` (with a `file_font` helper).
- `PlaterSession::register_text_font(path, bytes)` loads one `EmbossFont` per font descriptor;
  no bytes are written to the project. Missing descriptors fail with a message containing
  `UnknownFont`.
- `add_text_object(settings, bed_position) -> object index`;
  `add_text_volume(object, ProjectVolumeType, settings, transform) -> volume index`;
  `update_text_volume(object, volume, settings) -> bool` (false for empty text);
  `close_text_volume(object, volume, text) -> bool`;
  `text_volume_settings(object, volume) -> Option<TextVolumeSettings>`.
- Volume/object mutation lives in `crates/ares-core/src/project/domain/text.rs`, which keeps
  the `Project` fields private, allocates fresh ids, sorts new volumes stably by type, gives a
  new volume `extruder = 0` and a new object/volume `extruder = 1`, applies the `fix_3mf_tr`
  correction, keeps painting on mesh replacement, moves a last remaining volume's config to
  the object on `delete_volume`, collapses its transform into the instances, and marks the
  object in `split_objects` so slicing reloads the edited object. `ensure_on_bed(true)`
  (`allow_negative_z`) is in `project/domain/placement.rs`.

Deferred to slice E: `use_surface` cut, `per_glyph` projection and `from_surface` distance.
Slice B rejects `per_glyph = true` and stores `use_surface = false`. Save/load and slice parity
are checked by `crates/ares-cli/tests/orca_parity/plater_emboss_text.rs` and
`plater_emboss_rules.rs`.
