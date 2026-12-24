# Web plater Assemble (merge to multipart)

Every `file:line` is at OrcaSlicer v2.5.0-beta `40ecc66f7`. Paths are relative to `src/slic3r/GUI/`
unless noted. This slice ports the object list's "Assemble" action that merges selected objects
(or selected instances) into one multi-part object named `Assembly`. The CLI's
`merge_or_add_object` (`src/OrcaSlicer.cpp:732-760`) is a different function and is not a
reference.

## Source boundary

- **Menu and gate.** `MenuFactory::append_menu_item_merge_to_multipart_object`
  (`GUI_Factories.cpp:1336-1341`) calls `obj_list()->merge(true)`; it is added to the
  multi-selection menu (`:2218-2222`) when `ObjectList::can_merge_to_multipart_object`
  (`GUI_ObjectList.cpp:3757-3776`) accepts: the selection is non-empty, every selected item is an
  object or an instance (no volume), and no selected object is cut
  (`has_selected_cut_object`, `:3662-3678`). The printer is not SLA (Ares has no SLA mode).
- **Snapshot.** `ObjectList::merge(true)` takes the snapshot `"Assemble"`
  (`GUI_ObjectList.cpp:3226`), then removes the selected source objects/instances and appends the
  new object (`:3340-3361`). Selection becomes the new object.
- **Whole-object and instance selections.** `get_object_idxs` (`:3139-3210`):
  - without an instance item, the selected object rows are merged whole in object-list order
    (ascending object index; the browser click order is normalized); for a multi-instance object
    selected only by its row, only instance 0 supplies the transformation, and the source object
    is removed;
  - with any instance item, an object row selects all its instances; an object whose every
    instance is selected is split into one object per instance (`instances_to_separated_objects`,
    `:6306-6338`); a subset is extracted to a new object (`instances_to_separated_object`,
    `:6273-6304`, splitting further when several instances are selected). Existing selected
    objects stay in object order and all newly created instance objects follow in creation
    order; the original object keeps its unselected instances.
- **Merged object.** `ObjectList::merge(true)` (`:3232-3353`) creates one fresh object named
  `"Assembly"` with one fresh instance and appends it after every existing object; for each
  merged member it copies every volume with transformation
  `instance[0].matrix * volume.matrix` and keeps the volume's source transform (`new_volume->source`
  is copied; `bbs_3mf.cpp:8364` writes `get_matrix() * source.transform` as the part `matrix`).
  Filament is applied member by member after appending that member's volumes and calling
  `new_object->sort_volumes(true)` (`libslic3r/Model.cpp:1514-1535`: ModelPart, NegativeVolume,
  ParameterModifier, SupportBlocker, SupportEnforcer, precise-seam strong group before weak
  group, equal groups keep insertion order): a volume without its own `extruder` gets the
  source object's `extruder`; then, if the member object has exactly one volume and its config
  has `extruder`, `new_object->volumes.back()` gets that object's `extruder` — after the sort
  the back volume can belong to an earlier member (for example an earlier modifier), as
  upstream defines. Object config keys merge first value wins in member order (`:3280-3303`).
  Layer ranges use a `std::map<(min_z, max_z), ModelConfig>` (`libslic3r/Slicing.hpp:158-159`):
  emplace keeps the first range for equal bounds (`:3312-3313`) and stores ranges sorted by
  `(min_z, max_z)`, which determines overlapping-range precedence and saved order. Painted
  brim points are transformed by the member instance and later by the new instance inverse
  (`:3316-3324, 3336-3340`), any source instance 0 with `printable == false` makes the new
  instance unprintable (`:3308-3311`), and any source `auto_drop == false` makes the new
  object's `auto_drop` false (`:3312`). The new volumes therefore carry the members' world
  placement.
- **Placement normalization.** `new_object->ensure_on_bed()` grounds the merged object only when
  its `auto_drop` stayed true, shifting every instance by `-min_z` of the **model-part**
  volumes only (`libslic3r/Model.cpp:1896-1921` over `min_z()` at `:1632-1670`); then
  `center_around_origin()` with its default `include_modifiers = true` (`Model.hpp:518`)
  recenters on `full_raw_mesh_bounding_box()`, which includes **all** volumes including
  modifiers (`Model.cpp:1751-1756`), and translates the instance by that all-volume box center
  plus the existing z offset (`:1883-1894`), leaving `origin_translation` zero. The new
  instance's assemble transformation is set to that instance transformation. The resulting
  object is appended, plates are notified for the new object and removals, and the selected
  sources are deleted (`GUI_ObjectList.cpp:3326-3353`).
- **Fresh ids.** Object ids are global in Native (`ObjectBase::s_last_id`,
  `libslic3r/ObjectID.hpp:62-101`); deleting the highest-id object must not let a new object
  reuse its id and inherit its loaded `model_settings` entry (Ares looks up loaded metadata by
  object id, `domain/object_config.rs` and `export/saved.rs`). The project keeps a high-water
  mark initialized above every object/volume id the loaded file used (model resources,
  `model_settings` object and part ids, current objects) and shared by clone, paste, split and
  assemble.

## Ares destination boundary

- **Core, new `plater/assemble.rs` and `project/domain/assemble.rs`.**
  `PlaterSession::assemble(&mut self, objects: &[usize], instances: &[(usize, usize)])` takes
  object-row indices and instance-row `(object, instance)` pairs in the same two-tier selection
  as the GUI, validates the gate, ports the member ordering and split/extract semantics, builds
  the fresh `Assembly` object (one fresh instance, volumes with baked world transforms, kept
  source transforms and fresh ids, fresh object/identify ids from the project high-water mark,
  first-value config merge, per-member sort and filament application, sorted unique layer
  ranges, transformed brim points, printable/auto_drop off wins, grounded when auto-dropped and
  recentered), removes selected source objects/instances, appends the assembly, rebuilds plate
  membership from the final geometry, and drops removed arrange orders. `InvalidInput` for an
  empty/invalid selection or a cut object.
- **WASM.** `PlaterSession::assemble(objects, instances)` flattens instance pairs, rejects odd
  pair arrays, and returns the layout; `PlaterSnapshot`/undo handles the edit normally.
- **Web.** New `state/assemble.ts` maps the whole object/instance selection rows to the core
  call under the `"Assemble"` snapshot, applies the layout, refreshes the scene, and selects
  the new object. `ObjectMenu`'s multi-selection menu shows `Assemble` when the gate passes (no
  volume rows, no cut object), calls the shared state action, and the protocol/worker gain the
  `assemble` edit. Undo restores the source objects and selection.
- **Parity and browser tests.** Core tests pin geometry, instance-subset behavior, list-order
  config/parts, per-member filament application (modifier and support blocker), sorted layer
  ranges, deleted-id settings isolation, printable/auto_drop, and the cut gate; parity saves the
  assembled project and compares Native and Ares slicing in both lanes, including a rotated,
  non-uniformly scaled member and overlapping layer ranges; browser `plateAssemble.spec.ts`
  drives the object menu, including selecting the lower row first with different settings,
  checks the merged list/instance/volumes, saved project content, and undo/redo.
