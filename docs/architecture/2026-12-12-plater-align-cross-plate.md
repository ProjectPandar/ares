# Native plater Align and Center across plates

This specification removes the single-plate guard the shipped align
and multi-object Center slices kept on their operations: a
whole-object selection spanning several plates aligns (every
`AlignType`) and centers exactly as a same-plate selection does,
because upstream imposes no same-plate requirement on either path.
The source boundary is OrcaSlicer v2.5.0 at
`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`. It is the follow-up the
Align bottom/top slice deferred (`2026-12-12-plater-align-z.md`,
boundary 5) and the same correction the Distribute slice already
shipped for `distribute` (`2026-12-12-plater-distribute.md`).
Align top-bottom center (`CENTER_Z`) and Distribute top-bottom
(`DISTRIBUTE_Z`) remain deferred, each on its own upstream path.

## Upstream boundary

1. Align gate. `GLGizmoAlignment::can_align(type, align_parent)`
   (`src/slic3r/GUI/Gizmos/GLGizmoAlignment.cpp:533-536`) counts
   movable items through `get_items_count(type, align_parent)`
   (`:719-764`). The same-plate check — `find_instance` per
   selected instance, refusing with "All selected objects must be
   on the same plate" — sits only inside the `align_parent` branch
   (`:752-761`). Every menu item runs with `align_parent=false`
   (`MenuFactory::append_menu_item_align_distribute`,
   `GUI_Factories.cpp:2420-2476`, appended to both multi-selection
   menus at `:2229` and `:2255`), so the count is the selected
   instances with no plate condition (`can_align` then requires
   at least two, `:535`). `can_distribute` (`:538-542`) rides the
   same `get_items_count(type, false)`; the shipped Distribute
   slice removed Ares's plate gate for exactly this reason.
   The other `get_items_count` gates are independent of plates
   and unchanged: the Z Auto-Drop refusal (`:749-750`, `is_z` at
   `:737-738`) and the Z-to-plate refusal (`is_z &&
   align_parent`, `:740-741`).
2. Align mutation. `GLGizmoAlignment::align_objects`
   (`GLGizmoAlignment.cpp:57-76`) gated by `can_align` →
   extremum types `align_objects_generic` (`:277-445`), center
   types `align_to_center` (`:136-228`); the whole-instance
   objects branches enumerate the selected instances
   (`get_selected_objects_info`, `:594-619`, over
   `instance_box_in_frame`, `:33-44`) and shift each by
   `reference - own coordinate` via `apply_transformation`
   (`:704-706`) = `Selection::translate`
   (`src/slic3r/GUI/Selection.cpp:1758-1772`), written back by
   `GLCanvas3D::do_move` to `ModelObject::translate_instance`
   (`src/libslic3r/Model.cpp:1930-1935`). No plate is read on
   the `align_parent=false` path. The align-to-plate variant is
   the opposite shape — `get_parent_box` (`:672-700`) assumes
   the one plate the `:752-761` check enforces — and is not
   part of this change.
3. Center. The Center menu item
   (`MenuFactory::append_menu_item_center`, `GUI_Factories.cpp:2401-2420`,
   multi-selection append `:2224`) is enabled by View3D and
   not-already-centered alone (`:2411-2418`). `Selection::center`
   (`Selection.cpp:539-552`) takes the selected plate
   (`get_selected_plate()`, `:541`;
   `PartPlateList::get_selected_plate`, `PartPlate.cpp:6906-6913`,
   returns `m_current_plate`), computes
   `plate_center - selection_bbox_center` in XY over the union
   bbox (`get_bounding_box`, `Selection.cpp:994-1006`), and
   `move_to_center` (`:1246-1277`) adds that displacement to
   every selected instance. No same-plate or on-a-plate check
   exists on this path.

## Rust destination

Two removals in `ares-core`, no new operation and no protocol
change (the existing `align` and `center_objects` bindings carry
the object list, and the web multi-selection menu already calls
them for any whole-object multi-selection):

- `PlaterSession::align` (`crates/ares-core/src/plater/align.rs`)
  drops its `selection_plate` call. Every other guard stays:
  at least two selected instances (the `can_align` predicate),
  the Z Auto-Drop refusal, the extremum `1e-6` threshold, the
  center types' unconditional translate, and the empty-bbox
  rejection. This matches the shipped `distribute` in the same
  file, which has no plate constraint under the same
  `get_items_count(type, false)` count.
- `PlaterSession::center_objects`
  (`crates/ares-core/src/plater/center.rs`) takes the session's
  current plate as the target (upstream `get_selected_plate()`),
  replacing `selection_plate`, and reuses `center_on_plate`
  unchanged (union bbox, `plate_center - union_center` in XY,
  one shared displacement). It never falls back to a
  selection-derived plate: when there is no current plate to
  target, the operation is refused.

  The current plate cannot be absent at this call site in any
  session reachable through the public load paths, and the
  refusal branch covers the one state outside them.
  `current_plate` is a plain `usize` (`session.rs:36`),
  initialized to 0 at construction (`session.rs`, constructor),
  and every writer preserves `current_plate <
  plates.plates.len()` whenever the plate list is non-empty:
  `select_plate` validates the index before assigning
  (`current_plate.rs:9-17`), the arrange job's current-plate
  scope assigns only a bounds-checked plate
  (`arrange_job.rs`), `delete_plate` refuses to remove the sole
  plate (`plate_list.rs:353-355`) and steps the current plate
  back past a deletion at or before it
  (`session/plates.rs:36-38`), plate creation only appends,
  instance clearing never removes plates, and snapshot restore
  writes `plates` and `current_plate` from the same snapshot
  (`snapshot.rs:44-49`). The sibling `scale_to_fit` already
  indexes `center_origin(self.current_plate)` on this invariant
  (`scale_to_fit.rs:145`). The single state violating the
  precondition is a plate list emptied at load — a project
  whose saved metadata carries no `<plate>` entries, where
  upstream `get_selected_plate()` itself returns null
  (`PartPlate.cpp:6908-6911`) and `Selection::center` would
  dereference it (undefined behaviour, not ported). For that
  state `center_objects` refuses with `InvalidInput` instead
  of deriving a target plate from the selection.

- With both callers gone, `selection_plate` and its
  `plate_of_instance` helper (`center.rs:101-134`) have no
  remaining use and are removed. Single-object `center_object`
  keeps its own plate lookup unchanged (one object's plate is
  its target, upstream `Selection::center` on a one-object
  selection whose current plate is that object's plate in the
  GUI flow that reaches it).

Instance transforms stay in the stored per-plate-local
coordinates the shipped Distribute cross-plate slice already
established (its two-plate witness matches this probe's scene
exactly): the align reference and the center union/displacement
are computed over those common coordinates, so an object keeps
its plate membership and shifts within it.

## Oracle and tests

The standalone oracle is `tools/chain-probe/align-cross-plate.cpp`.
It loads a 3MF through `Model::read_from_archive`, enumerates
every object's instance bounding box, and per mode applies the
Align front displacement (reference `bbox.min.y()`, 1e-6 gate)
or the shared Center displacement to plate 0
(`Selection::center` with current plate 0), stores the result
with `store_bbs_3mf`, reloads it, and slices the whole model
through `Print`. A `control` mode stores and slices without an
action.

The tracked fixture is
`tests/parity/planar-cut/align-cross-plate-two-objects.3mf`,
generated from the tracked align-front fixture by
`tools/chain-probe/align-cross-plate-fixture.py` (the same plate
split the Distribute two-plate fixture uses: the second object's
`model_instance` moved into a second `<plate>` with
`plater_id` 2 in `Metadata/model_settings.config`). Two
identical cut-prism objects: object 0 on plate 1 at (80, 50, 6),
bbox x 55..105 / y 43..57; object 1 on plate 2 at (200, 80, 6),
bbox x 175..225 / y 73..87; z 0..12 both. Expected: Align front
— reference `y_min` 43, object 0 untouched, object 1 displaced
(0, -30, 0); Center — union centre (140, 65) to plate-0 centre
(135.5, 136), shared displacement (-4.5, +71, 0) on both.

The parity tests drive the public web session over this fixture
in both official and seeded lanes: assert the plate split,
apply `alignFront` and `centerObjects` to both objects, and
compare the scene instance matrices against the probe receipts
(whole G-code is not compared for the cross-plate cells — the
probe slices the whole model as one plate while the session
slices per plate, the Distribute two-plate precedent). A
real-app test drives the same actions through the object-list
selection and the multi-object `ObjectMenu` (Center and Align
front) and asserts the resulting scene instance matrices and
plate membership. The existing single-plate
align/distribute/center cases keep passing unchanged.

Opening a project in the app assigns every object to a plate by
its position, not by the saved `<plate>` record
(`PartPlate.cpp:8690`, `reload_all_objects` `:7490-7537`), so the
real-app test uses
`tests/parity/planar-cut/align-cross-plate-second-plate.3mf`: the
tracked fixture with the second build item moved by one plate
stride (324 mm) to (524, 80, 6), saved by the original's
`--export-3mf`. The Native probe gives (524, 50, 6) for Align
front, and (-86.5, 121, 6) and (357.5, 151, 6) for Center. After
Center object 0 lies outside plate 1 and leaves it
(`PartPlateList::notify_instance_update`, `:7281-7291`).

## Deferred scope

- Align top-bottom center (`CENTER_Z`) and Distribute
  top-bottom (`DISTRIBUTE_Z`) — separate upstream paths under
  the same `is_z` Auto-Drop gate; each its own slice after this
  removal.
- Align-to-parent for X/Y in the Move gizmo panel
  (`align_parent=true`: plate-box reference, single item
  allowed) — that path keeps its same-plate requirement
  upstream (`:752-761`), so it is not part of this removal.
  Object-coordinate-system alignment (`reference_basis`)
  likewise.
- Center volume mode (`Selection::center_plate`) and
  partially selected instances; GUI snapshots, selection and
  notification work around the actions.
