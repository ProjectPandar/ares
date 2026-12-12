# Native plater Center for a multi-object selection

This specification ports the model-data behavior behind OrcaSlicer's Center
object menu action for a multi-object selection in instance mode: every
selected object shifts by one shared displacement so the selection's union
bounding box lands centered on its plate. The source boundary is
OrcaSlicer v2.5.0 at `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`. It extends
the single-object Center (`2026-12-12-plater-center.md` is the Center slice's
spec series; the core precedent is `crates/ares-core/src/plater/center.rs`)
to the selection the desktop GUI already offers in its multi-selection menu.

## Upstream boundary

The Center menu item is `MenuFactory::append_menu_item_center`
(`GUI_Factories.cpp:2401-2420`), whose handler calls
`plater()->center_selection()` (`:2405`). Besides the object menu (`:1761`)
it is appended in `MenuFactory::multi_selection_menu()`: directly after the
merge item in the non-volume branch (`:2224`, followed by Drop at `:2225`,
the transform submenu, and Align/Distribute at `:2229`), and again in the
multi-volume branch (`:2250`). The enable predicate
(`GUI_Factories.cpp:2411-2418`) requires the View3D canvas and the selection
bounding-box center not already equal to the plate center.

1. `Plater::center_selection` (`Plater.cpp:22405`) →
   `Plater::priv::center_selection` (`Plater.cpp:10931-10934`) →
   `View3D::center_selected` (`GUI_Preview.cpp:190-195`) →
   `GLCanvas3D::do_center` (`GLCanvas3D.cpp:6025-6031`) →
   `Selection::center`.
2. `Selection::center` (`Selection.cpp:539-552`) takes the currently
   selected plate (`get_selected_plate()`, `:541`), computes
   `distance = plate_center - get_bounding_box().center()` in XY with z
   forced to 0 (`:544-548`), calls `move_to_center(distance)` (`:550`) and
   then `do_move` (`:551`), which writes the GLVolume offsets back to the
   model instances.
3. `Selection::get_bounding_box` (`Selection.cpp:994-1006`) is the union
   over the selected GLVolumes of their transformed convex-hull bounding
   boxes. For fully selected instances that is the union of the objects'
   instance bounding boxes.
4. `Selection::move_to_center` (`Selection.cpp:1246-1277`) in Instance mode
   adds the displacement to the instance offset of every fully selected
   instance (`:1265-1267`); a partially selected instance instead moves its
   volume offset (the volume-mode remainder, deferred here).
5. The model write-back behind the instance offsets is
   `ModelObject::translate_instances` / `translate_instance`
   (`Model.cpp:1923-1935`): `instance->set_offset(instance->get_offset() +
   vector)` per selected instance, one common vector for the whole
   selection, preserving relative placement.

## Rust destination

`PlaterSession::center_objects(objects)` in
`crates/ares-core/src/plater/center.rs`, sharing one helper with
`center_object` (no parallel path):

- The selection is a set of object indices; duplicates collapse. Every
  listed object must exist and have at least one instance, and all selected
  instances must sit on one plate — the plate of the selection, matching
  the single selected plate `Selection::center` reads (`Selection.cpp:541`).
  A cross-plate selection is rejected here and deferred (below).
- The displacement is `plate_center - union_bbox_center` in XY, z
  unchanged, the union over every instance of every selected object
  (`Selection.cpp:539-552`, `:994-1006`). Already centered is a no-op (the
  `GUI_Factories.cpp:2411-2418` enable predicate).
- Every selected instance offset shifts by that one vector
  (`Selection.cpp:1246-1277`, `Model.cpp:1923-1935`).

The WASM `PlaterSession` binding adds a `centerObjects` method beside
`centerObject`; the worker protocol carries the object list, the public
TypeScript declaration exposes it, and the web multi-selection menu's Center
item calls it through the session state layer, which refreshes the scene
from the returned layout like the other instance edits.

## Oracle and tests

The standalone oracle is `tools/chain-probe/center-multi.cpp`. It loads a
3MF through `Model::read_from_archive`, unions every object's instance
bounding box, applies the shared displacement to every object's instances,
stores the result with `store_bbs_3mf`, reloads it, and slices the whole
model through `Print`. A `control` mode stores and slices without the
action.

The fixture is script-generated from the tracked single-object Center
fixture by `tools/chain-probe/center-multi-fixture.py` (a second cut-prism
object added on the same plate), and the committed fixture
`tests/parity/planar-cut/center-multi-two-objects.3mf` is that archive's
Native resave: loaded and stored by Native through `store_bbs_3mf` (the
writer GUI Save Project uses), the saved build items read
`objectid=2 … 80 50 6` and `objectid=4 … 120 80 6`, printable — the state
the GUI saves with two objects moved on one plate (Object Manipulation
positions (80, 50, 6) and (120, 80, 6)). Probe-verified: loading the resave
reproduces the generated archive's model exactly (same instance offsets,
meshes and bed bounds), and both forms center by the same shared
displacement (+35.5, +71, 0) to the plate center (135.5, 136). The parity
tests drive the public web session, center both objects through
`centerObjects`, and compare the instance matrices and the whole G-code
against the probe in both official and seeded lanes.

## Deferred scope

- The Align/Distribute submenu (`GUI_Factories.cpp:2420-2476` →
  `GLGizmoAlignment`): separate premise, needs submenu UI and distribution
  math.
- Volume mode and partially selected instances (volume-offset path,
  `Selection.cpp:1256-1272`), including multi-volume selections (the
  `GUI_Factories.cpp:2250` branch).
- Cross-plate selections (one displacement computed against the selected
  plate, `Selection.cpp:541-548`); this slice requires one plate.
- `do_center_plate` (`GLCanvas3D.cpp:6041-6047`) plate-volume centering.
- Multi-object Drop (selection-level `min_z` across objects).
- GUI snapshots, selection and notification work around the action.
