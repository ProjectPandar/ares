# Native plater Align top-bottom center and Distribute top-bottom for a multi-object selection

This specification ports the model-data behavior behind OrcaSlicer's
"Align top-bottom center" (CENTER_Z) and "Distribute top-bottom"
(DISTRIBUTE_Z) items of the Align/Distribute submenu for a
whole-instance multi-object selection: centering moves every selected
instance on Z so its bounding-box centre meets the selection
bounding-box centre, and distributing moves only the interior
instances on Z to equally spaced bounding-box centres with the
endpoints fixed. The source boundary is OrcaSlicer v2.5.0 at
`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`. It is the last slice of
the Align/Distribute submenu after the Align bottom/top slice
(`2026-12-12-plater-align-z.md`) and the cross-plate slice
(`2026-12-12-plater-align-cross-plate.md`): upstream both items share
the same `is_z` Auto-Drop condition and the same bbox-centre
coordinate on axis 2, so the Rust destination is one more value of
`AlignType` on the center path of the existing `align` operation and
one more value of `DistributeType` on the existing `distribute`
operation, plus the Auto-Drop condition on `distribute` for the Z
type.

## Upstream boundary

The Align/Distribute submenu is
`MenuFactory::append_menu_item_align_distribute`
(`GUI_Factories.cpp:2420-2476`): a `run` lambda dispatching to
`GLGizmoAlignment::align_objects` / `distribute_objects`
(`:2429-2435`), the item table starting with the three distribute
items ("Distribute top-bottom (Z)" = `AlignType::DISTRIBUTE_Z` at
`:2447`) and ending with the Z aligns ("Align bottom (-Z)" =
`AlignType::Z_MIN` at `:2457`, "Align top-bottom center (Z)" =
`AlignType::CENTER_Z` at `:2458`, "Align top (+Z)" =
`AlignType::Z_MAX` at `:2459`), and per-item enable predicates
through `can_align` / `can_distribute` (`:2423-2428`). It is appended
in `MenuFactory::multi_selection_menu()`: the whole-object branch
(`:2229`, beside Center `:2224`) and the multi-volume branch
(`:2255`). The menu constructs the helper on the View3D canvas with
object coordinate system off, so both items use the world axes.

1. Center: `GLGizmoAlignment::align_objects(AlignType::CENTER_Z)`
   (`src/slic3r/GUI/Gizmos/GLGizmoAlignment.cpp:57-76`, gated by
   `can_align` at `:58-60`; `CENTER_Z` case `:66`) →
   `align_to_center` (`:136-228`; `operation_name` is `"Z Center"`
   at `:138`, `basis = reference_basis(align_parent)` at `:140` is
   the identity here). The whole-instance objects branch
   (`:207-228`) is taken when the selection is not a
   single-instance parts selection; that parts branch is deferred
   here. `get_selected_objects_info` (`:594-619`) enumerates every
   selected (object, instance) with its world bbox from
   `instance_box_in_frame` (`:33-44`) and yields the union `big_bb`;
   `selection_center = get_current_coord("Z Center", big_bb)` is
   `big_bb.center().z()` (`get_current_coord` `:544-568`, Z Center
   case `:566-567`). Each instance moves by
   `generate_displacement("Z Center", selection_center - own
   bbox.center().z())` (`:219-224`; the Z displacement form is at
   `:570-581`) via `apply_transformation` (`:704-706`) =
   `Selection::translate(object_idx, instance_idx, displacement)`
   (`src/slic3r/GUI/Selection.cpp:1758-1772`, with `basis *
   displacement`; identity here). This path has no `1e-6` threshold:
   every instance is translated by exactly the centre offset,
   including zero. `finish_operation` (`:709-718`) then runs
   `GLCanvas3D::do_move`, which writes the offsets back via
   `ModelObject::translate_instance`
   (`src/libslic3r/Model.cpp:1930-1935`).
2. Distribute: `GLGizmoAlignment::distribute_objects` (`:78-94`,
   gated by `can_distribute` at `:80-82`; `DISTRIBUTE_Z` case
   `:89`) → `distribute_z` (`:267-274`, coordinate
   `obj.center.z()`, axis 2) → `distribute_objects_generic`
   (`:447-531`). The whole-instance objects branch (`:498-531`)
   sorts the selected instances by bbox centre on Z (`:508-511`);
   `min_coord` / `max_coord` are the first/last sorted centres and
   `interval = (max_coord - min_coord) / (n - 1)` (`:513-516`);
   only interior entries (`i = 1..n-2`, `:517`) move, to
   `min_coord + i * interval`, when the offset exceeds `1e-6`
   (`:518-529`), via the same `apply_transformation` /
   `Selection::translate` / `do_move` write-back. The endpoints
   never move. The parts branch (`:450-497`) is deferred here.
3. `can_align` requires at least two movable items (`:533-536`);
   `can_distribute` requires at least three (`:538-542`). Both
   count through `get_items_count(type, false)` (`:719-764`). For
   Z types (`is_z` covers `Z_MIN` / `CENTER_Z` / `Z_MAX` /
   `DISTRIBUTE_Z`, `:737-738`) the count additionally refuses —
   returns 0, disabling the menu item — when any selected object
   has Auto-Drop on (`:749-750`). Auto-Drop is the per-object
   `ModelObject::auto_drop` bool, shared by all instances of the
   object; the GUI sets it through the multi-selection menu's
   "Auto Drop" check item (`append_menu_item_set_auto_drop`,
   `GUI_Factories.cpp:2670-2691`, appended at `:2240` and `:2271` →
   `Selection::set_auto_drop`, `Selection.cpp:658-676`). In a saved
   2.5 archive it is the `<object auto_drop>` attribute of
   `Metadata/model_settings.config` (written at
   `src/libslic3r/Format/bbs_3mf.cpp:8313`); on load the metadata
   value wins, falling back to the legacy 2.4.x build-item
   attribute (`bbs_3mf.cpp:2263-2270`, legacy collected at
   `:4131-4132`). Because the condition has already refused every
   selected object with Auto-Drop on, `do_move`'s post-move drop
   cannot re-ground the result: that drop is gated on the same flag
   (`GLCanvas3D.cpp:5768`, `mo->auto_drop && ...`), so with
   Auto-Drop off the direct Z translate above is the whole model
   mutation and a raised or sunk object keeps its aligned Z.
4. Z cannot align to the plate: `is_z && align_parent` returns 0
   with "Aligning to the plate is available in X and Y only"
   (`:740-741`), so neither item has a reachable align-to-plate
   form. The `align_parent=true` branches (`:147-181` for center)
   are likewise only reached from the Move gizmo panel and stay
   deferred.
5. The same-plate check in `get_items_count` sits only in the
   `align_parent` branch (`:752-761`), so on the menu path a
   selection spanning plates acts as one set. The shipped aligns
   and distributes already follow this (no plate condition); this
   slice keeps that.

## Rust destination

One more value of `AlignType` (`ZCenter`, the ported value of
`CENTER_Z`) on the existing `PlaterSession::align` operation in
`crates/ares-core/src/plater/align.rs`, riding the center path on
axis 2, and one more value of `DistributeType` (`Z`, the ported
value of `DISTRIBUTE_Z`) on the existing `distribute` operation in
the same file, riding `distribute_objects_generic` on axis 2. The
shipped aligns and distributes keep their exact current behavior.

- The selection is a set of object indices; duplicates collapse.
  Every listed object must exist and have at least one instance.
- At least two selected instances are required for the center
  align (the `can_align` predicate) and at least three for the
  distribute (the `can_distribute` predicate). For both Z types
  the Auto-Drop condition of boundary 3 applies: the operation is
  refused when any selected object has Auto-Drop on. The
  object-level value is read the same way `align` already reads it
  for `ZMin` / `ZMax` — the first instance's flag
  (`first().is_none_or(auto_drop)`), mirroring the upstream
  per-object bool — through one shared predicate over the selected
  instances that both `align` and `distribute` call, so the two
  operations cannot drift apart. A refusal returns the same error
  as the too-few-instances case (the disabled menu item); no
  distinct message is invented. Loading follows the same
  precedence as the shipped Z aligns (boundary 3).
- Center: each instance's coordinate is its model-part bbox centre
  on Z, read through `selection::instance_bounding_box` (the
  counterpart of `instance_box_in_frame`); the reference is the
  union bbox centre on Z; each instance shifts by
  `reference - own centre` on Z through `selection::translate`
  (the `Selection::translate` counterpart) unconditionally — no
  threshold, matching `align_to_center`. Distribute: each
  instance's coordinate is its bbox centre on Z; the sorted
  endpoint centres fix `interval = (max - min) / (n - 1)`; only
  interior instances shift, by `min + i * interval - own centre`,
  when the shift exceeds `1e-6`. An instance with no model-part
  volume keeps the upstream empty-box centre (the origin), as for
  the shipped distributes. No post-move drop is applied (boundary
  3). The other axes are unchanged.

The WASM `PlaterSession` bindings gain one type code each on the
existing typed methods (appended after the existing codes: align
8 = `ZCenter`, distribute 2 = `Z`); the worker protocol carries the
align/distribute type with the object list, the public TypeScript
declarations expose both, and the web multi-selection menu gains
"Distribute top-bottom" below "Distribute front-back" and "Align
top-bottom center" between "Align bottom" and "Align top", in
upstream order (`GUI_Factories.cpp:2445-2447`, `:2457-2459`),
enabled for a whole-object selection with Auto-Drop off on every
selected object (and at least three instances for the distribute)
and disabled while slicing, refreshing the scene from the returned
layout like the other instance edits.

## Oracle and tests

The standalone oracle is
`tools/chain-probe/align-centerz-distributez.cpp`. It loads a 3MF
through `Model::read_from_archive`, refuses both Z items while any
object has Auto-Drop on, enumerates every selected instance's
bbox, and per mode either moves every instance to the selection
bbox centre on Z (align-center-z) or respaces only the interior
instances to equal centre spacing on Z (distribute-z), stores the
result with `store_bbs_3mf`, reloads it, and slices the whole
model through `Print`. A `control` mode stores and slices without
the action.

The tracked fixture is
`tests/parity/planar-cut/align-centerz-distributez-three-objects.3mf`.
It is Native-written: `tools/chain-probe/align-centerz-distributez-fixture.py`
first builds the Auto-Drop-off state (metadata and build-item
`auto_drop="0"` on all three objects; instance offsets
(60, 50, 4), (90, 95, -3) and (180, 110, -5) over the cut-prism
mesh, bed z ranges -2..10, -9..3 and -11..1, bbox centres z
4, -3 and -5) from
`tests/parity/planar-cut/distribute-three-objects.3mf`, and the
tracked bytes are that archive resaved by the official oracle in
control mode. The resave is not byte-deterministic (repeated
official saves of the same model differ, same size), so the
fixture is frozen by sha256 and regenerated by re-running the
fixture script plus the official control resave and re-freezing.
Every object intersects the bed in the control and in both
resulting states (center: all bed -6.5..5.5; distribute: bed
-2..10, -6.5..5.5 and -11..1), so all three states slice; a
floating object would fail the whole-model slice with an empty
first layer (`GCode.cpp:2400-2402`). The expected outcomes are
selection centre z -0.5 with displacements (0, 0, -4.5),
(0, 0, +2.5) and (0, 0, +4.5) for Align top-bottom center, and
sorted centres -5 / -3 / 4 with interval 4.5 and only the interior
object displaced (0, 0, +2.5) for Distribute top-bottom; X/Y are
unchanged. The parity tests drive the public web session, run both
items through the typed bindings, and compare the instance
matrices and the whole G-code against the probe in both official
and seeded lanes; a separate web test drives the same items
through the real multi-object menu. The shipped align and
distribute tests keep passing through the existing binding codes.

## Deferred scope

- Align-to-parent for X/Y in the Move gizmo panel (plate or
  instance target, the `align_parent` branches) — for Z it is
  unreachable upstream (boundary 4). Object-coordinate-system
  alignment (`reference_basis`) on any axis likewise.
- Parts/volume-mode center and distribute (the
  `is_parts_selection` branches of `align_to_center` and
  `distribute_objects_generic`) and cut-object parts, including
  the multi-volume menu branch (`GUI_Factories.cpp:2255`).
- The web Auto Drop toggle for loaded objects
  (`append_menu_item_set_auto_drop` / `Selection::set_auto_drop`);
  in the web UI these Z items are reachable on objects loaded with
  Auto-Drop off, and the scene exposes the state for the predicate.
- GUI snapshots, selection and notification work around the
  actions.
