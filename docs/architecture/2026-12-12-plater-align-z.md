# Native plater Align bottom and Align top for a multi-object selection

This specification ports the model-data behavior behind OrcaSlicer's
"Align bottom" (Z_MIN) and "Align top" (Z_MAX) items of the
Align/Distribute submenu for a whole-instance multi-object selection:
every selected instance shifts on Z so its bounding-box minimum (Align
bottom) or maximum (Align top) meets the selection extremum of that
coordinate. The source boundary is OrcaSlicer v2.5.0 at
`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`. It is the next slice of the
Align/Distribute submenu after the Distribute left-right /
front-back slice (`2026-12-12-plater-distribute.md`): upstream routes
`Z_MIN` and `Z_MAX` through the one `align_objects_generic` function,
the same dispatch the front/back and left/right aligns ride, so the
Rust destination is two more values of the existing `AlignType` on the
one `align` operation, plus the Z-only Auto-Drop gate that
`get_items_count` imposes on every Z type. Align top-bottom center
(`CENTER_Z`, `align_to_center`) and Distribute top-bottom
(`DISTRIBUTE_Z`, `distribute_objects_generic` axis 2) are separate
upstream paths and stay deferred.

## Upstream boundary

The Align/Distribute submenu is
`MenuFactory::append_menu_item_align_distribute`
(`GUI_Factories.cpp:2420-2476`): a `run` lambda dispatching to
`GLGizmoAlignment::align_objects` / `distribute_objects` (`:2429-2435`),
the item table ending with "Align bottom (-Z)" =
`AlignType::Z_MIN` (`:2457`), "Align top-bottom center (Z)" =
`AlignType::CENTER_Z` (`:2458`) and "Align top (+Z)" =
`AlignType::Z_MAX` (`:2459`), and per-item enable predicates through
`can_align` / `can_distribute` (`:2423-2428`). It is appended in
`MenuFactory::multi_selection_menu()`: the whole-object branch
(`:2229`, beside Center `:2224`) and the multi-volume branch
(`:2255`). The menu constructs the helper on the View3D canvas with
object coordinate system off, so aligns use the world axes.

1. `GLGizmoAlignment::align_objects(AlignType::Z_MAX)` and
   `align_objects(AlignType::Z_MIN)`
   (`src/slic3r/GUI/Gizmos/GLGizmoAlignment.cpp:57-76`, gated by
   `can_align` at `:58-60`; cases `:71-72`) →
   `align_to_z_max` (`:229-238`, coordinate `obj.bbox.max.z()`,
   `displacement.z() = target - current_max`) /
   `align_to_z_min` (`:239-248`, coordinate `obj.bbox.min.z()`,
   `displacement.z() = target - current_min`) →
   `align_objects_generic` (`:277-445`).
2. The whole-instance objects branch is taken when the selection is
   not a single-instance parts selection; the parts branch is
   deferred here. In that branch (`:411-443`),
   `get_selected_objects_info` (`:594-619`) enumerates every selected
   (object, instance) with its world bbox from `instance_box_in_frame`
   (`:33-44`). `reference_coord` is the minimum of `bbox.min.z()`
   (Z_MIN) or the maximum of `bbox.max.z()` (Z_MAX) over the selection
   (`:422-430`); each instance shifts by `reference - own coordinate`
   on Z only when the displacement norm exceeds `1e-6` (`:437-439`),
   applied via `apply_transformation` (`:704-707`) =
   `Selection::translate(object_idx, instance_idx, displacement)`
   (`src/slic3r/GUI/Selection.cpp:1758-1772`, with `basis *
   displacement`; the identity basis on this path), then
   `finish_operation` runs `GLCanvas3D::do_move`, which writes the
   offsets back to the model. The write-back is
   `ModelObject::translate_instance` (`src/libslic3r/Model.cpp:1930-1935`):
   `instance->set_offset(instance->get_offset() + vector)`.
3. `can_align` requires at least two movable items (`:533-536`).
   For Z types the count comes from `get_items_count(type, false)`
   (`:719-764`), which additionally refuses (returns 0, with a
   `why_not` reason) when any selected object has Auto-Drop on:
   `is_z` covers `Z_MIN` / `CENTER_Z` / `Z_MAX` / `DISTRIBUTE_Z`
   (`:737-738`) and the Auto-Drop check is at `:749-750` ("Turn off
   Auto-Drop for the selected objects to move them in Z"). Auto-Drop
   is the per-object `ModelObject::auto_drop` bool, shared by all
   instances of the object; the GUI sets it through the
   multi-selection menu's "Auto Drop" check item
   (`append_menu_item_set_auto_drop`, `GUI_Factories.cpp:2670-2691` →
   `Selection::set_auto_drop`, `Selection.cpp:658-676`). In a saved
   2.5 archive it is the `<object auto_drop>` attribute of
   `Metadata/model_settings.config` (written at
   `src/libslic3r/Format/bbs_3mf.cpp:8313`); on load the metadata
   value wins, falling back to the legacy 2.4.x build-item attribute
   (`bbs_3mf.cpp:2263-2270`, legacy collected at `:4131-4132`).
   Because the gate has already refused every selected object with
   Auto-Drop on, `do_move`'s post-move drop cannot re-ground the
   result: that drop is gated on the same flag
   (`GLCanvas3D.cpp:5768`, `mo->auto_drop && ...`), so with Auto-Drop
   off the direct Z translate above is the whole model mutation and
   a raised or sunk object keeps its aligned Z.
4. Z cannot align to the plate: `is_z && align_parent` returns 0
   with "Aligning to the plate is available in X and Y only"
   (`:740-741`). The `align_parent=true` form is exposed only by the
   Move gizmo panel (`GizmoObjectManipulation.cpp`, align mode combo
   and `align_objects(type, m_align_to_parent)` at `:1009`), where
   the Z icons are disabled by this gate. There is no reachable
   Z-to-plate align; X/Y align-to-plate (single item allowed, plate
   box reference) is a separate path, deferred below.
5. The same-plate check for `align_parent=false` does not exist
   upstream: in `get_items_count` it sits only in the `align_parent`
   branch (`:752-761`). The shipped align slices nevertheless keep
   Ares's existing single-plate guard in `align()`; that guard is
   left unchanged by this slice and its removal is deferred to a
   separate premise.

## Rust destination

Two more values of `AlignType` (`ZMin` / `ZMax`, the ported values of
`Z_MIN` / `Z_MAX`) on the existing `PlaterSession::align` operation in
`crates/ares-core/src/plater/align.rs`, riding the
`align_objects_generic` extremum path on axis 2. The in-plane aligns
keep their exact current behavior.

- The selection is a set of object indices; duplicates collapse.
  Every listed object must exist and have at least one instance.
  The selection must sit on one plate, like the shipped aligns
  (boundary 5; unchanged here).
- At least two selected instances are required (the `can_align`
  predicate). For the Z types the Auto-Drop gate of boundary 3
  applies on top: the operation is refused when any selected object
  has Auto-Drop on. The object-level value is read the same way Ares
  export already derives the object-wide carrier — the first
  instance's flag (`crates/ares-core/src/project/export/scene.rs:142-145`,
  `first().is_none_or(auto_drop)`), mirroring the upstream per-object
  bool loaded from object metadata or the legacy build item. The
  refusal returns the same error as the `< 2` `can_align == false`
  case (the disabled menu item); no distinct message is invented.
  Loading follows the same precedence (boundary 3): in
  `crates/ares-core/src/project/load/assemble.rs` a present object
  metadata `auto_drop` (parsed as a binary bool) wins over the
  build-item attribute, which a Native 2.5 save no longer writes;
  absent metadata keeps the build item's flag.
- Each instance's coordinate is its model-part bbox extremum on Z,
  read through `selection::instance_bounding_box` (the counterpart of
  `instance_box_in_frame`): `bbox.min.z()` for `ZMin`, `bbox.max.z()`
  for `ZMax`. The reference is the extremum of that coordinate over
  the selection; each instance shifts by `reference - own coordinate`
  on Z through `selection::translate` (the `Selection::translate`
  counterpart) when the shift exceeds the `1e-6` displacement
  threshold the extremum aligns use (`:437-439`). No post-move drop
  is applied (boundary 3). An instance with no model-part volume is
  rejected, as for the shipped aligns. The other axes are unchanged.

The WASM `PlaterSession` binding gains two type codes on the existing
typed align method (appended after the existing 0–5: 6 = `ZMin`,
7 = `ZMax`); the worker protocol carries the align type with the
object list, the public TypeScript declaration exposes it, and the
web multi-selection menu's "Align bottom" and "Align top" items call
it through the session state layer below "Align back", in upstream
order (`GUI_Factories.cpp:2457-2459`), enabled for a whole-object
selection holding at least two instances with Auto-Drop off on every
selected object and disabled while slicing, refreshing the scene from
the returned layout like the other instance edits. The web scene
exposes each instance's Auto-Drop state for that predicate.

## Oracle and tests

The standalone oracle is `tools/chain-probe/align-z.cpp`. It loads a
3MF through `Model::read_from_archive`, refuses the Z aligns while any
object has Auto-Drop on, enumerates every object's instance bounding
box, takes the `z_min` / `z_max` reference over the selection, and
moves every instance by the per-instance Z displacement for the
requested mode (align-bottom or align-top), stores the result with
`store_bbs_3mf`, reloads it, and slices the whole model through
`Print`. A `control` mode stores and slices without the action.

The tracked fixture is
`tests/parity/planar-cut/align-z-two-objects.3mf`. It is
Native-written: `tools/chain-probe/align-z-fixture.py` first builds
the Auto-Drop-off sunk state (metadata and build-item
`auto_drop="0"` on both objects; instance offsets (60, 50, -2) and
(180, 80, -4) over the align-front cut-prism mesh, bed z ranges
-8..4 and -10..2) from
`tests/parity/planar-cut/align-front-two-objects.3mf`, and the
tracked bytes are that archive resaved by the official Native oracle
in control mode. The resave is not byte-deterministic (repeated
official saves of the same model differ, same size), so the fixture
is frozen by sha256
`3877b0e8c38c8b01cb6fc91e66038c6d291d3fcf8319b7c36503d7a0f340b0bf`
and regenerated by re-running the fixture script plus the official
control resave and re-freezing. Every object touches or sinks below
the bed in the control and in both aligned states (align-bottom:
both bed -10..2; align-top: both bed -8..4), so all three states
slice; a floating object would fail the whole-model slice with an
empty first layer (`GCode.cpp:2400-2402`). The expected outcomes are
reference `z_min` -10 with object 0 displaced (0, 0, -2) and object 1
untouched for Align bottom, and reference `z_max` 4 with object 1
displaced (0, 0, +2) and object 0 untouched for Align top; X/Y are
unchanged. The parity tests drive the public web session, align both
objects through the typed binding, and compare the instance matrices
and the whole G-code against the probe in both official and seeded
lanes; the in-plane align tests keep passing through the existing
binding codes.

## Deferred scope

- Align top-bottom center (`CENTER_Z`) and Distribute top-bottom
  (`DISTRIBUTE_Z`) — separate upstream paths under the same is_z
  Auto-Drop gate (`GLGizmoAlignment.cpp:737-751`); each a narrow
  slice on this seam (`align_to_center` / `distribute`).
- Align-to-parent for X/Y in the Move gizmo panel (plate or instance
  target, the `align_parent` branches) — for Z it is unreachable
  upstream (boundary 4). Object-coordinate-system alignment
  (`reference_basis`) on any axis likewise.
- The existing align single-plate guard: upstream
  `align_parent=false` imposes no same-plate requirement
  (`:752-761` sits in the align_parent branch); removing the guard
  from the shipped aligns is a separate premise.
- Parts/volume-mode Z aligns (the `is_parts_selection` branches of
  `align_objects_generic`) and cut-object parts, including the
  multi-volume menu branch (`GUI_Factories.cpp:2255`).
- The web Auto Drop toggle for loaded objects
  (`append_menu_item_set_auto_drop` / `Selection::set_auto_drop`);
  in the web UI the Z items are reachable on objects loaded with
  Auto-Drop off, and the scene exposes the state for the predicate.
- GUI snapshots, selection and notification work around the action.
