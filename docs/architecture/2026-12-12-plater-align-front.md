# Native plater Align front for a multi-object selection

This specification ports the model-data behavior behind OrcaSlicer's
"Align front" (-Y) item of the Align/Distribute submenu for a whole-instance
multi-object selection: every selected instance shifts in Y so its front
(bounding-box minimum Y) lands on the smallest front over the selection.
The source boundary is OrcaSlicer v2.5.0 at
`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`. It is the first slice of the
Align/Distribute submenu and extends the multi-object Center operation
(`2026-12-12-plater-center-multi.md`; core precedent
`crates/ares-core/src/plater/center.rs`) with the selection-level alignment
the desktop GUI already offers beside Center.

## Upstream boundary

The Align/Distribute submenu is
`MenuFactory::append_menu_item_align_distribute`
(`GUI_Factories.cpp:2420-2476`): a `run` lambda dispatching to
`GLGizmoAlignment::align_objects` / `distribute_objects` (`:2429-2435`), the
item table (`:2443-2460`) with "Align front (-Y)" = `AlignType::Y_MIN`
(`:2453`), and per-item enable predicates through `can_align` /
`can_distribute` (`:2423-2428`). Besides the object menu (`:1766` region)
and the part/instance menus (`:1825`, `:1850`, `:1876`) it is appended in
`MenuFactory::multi_selection_menu()`: the whole-object branch (`:2229`,
beside Center `:2224` and Drop `:2225`) and the multi-volume branch
(`:2255`). The menu constructs the helper on the View3D canvas with object
coordinate system off, so alignments use the world axes.

1. `GLGizmoAlignment::align_objects(AlignType::Y_MIN)`
   (`src/slic3r/GUI/Gizmos/GLGizmoAlignment.cpp:57-76`) →
   `align_to_y_min` (`:106-114`) → `align_objects_generic` (`:277-445`)
   with `get_coord = bbox.min.y()` and
   `set_coord: displacement.y() = target - current_min`.
2. The whole-instance branch is taken when the selection is not a
   single-instance parts selection (`is_parts_selection(false)`,
   `:621-627`); the parts branches (`:330-409`) are deferred here.
3. In that branch (`:411-443`), `get_selected_objects_info` (`:594-618`)
   enumerates every selected (object, instance) with its world bounding
   box from `instance_box_in_frame` (`:33-44`): the model-part mesh boxes
   through the instance × volume matrices (identity basis on the menu
   path). `reference_coord` is the minimum `bbox.min.y()` over the
   selection (`:422-430`); each instance whose displacement norm exceeds
   `1e-6` shifts by `(0, reference_coord - own bbox.min.y(), 0)`
   (`:432-440`) through `apply_transformation` (`:704-706`).
4. `apply_transformation` is a per-instance `Selection::translate(object,
   instance, displacement)` (`src/slic3r/GUI/Selection.cpp:1758-1772`),
   which adds the displacement to every GLVolume instance offset of that
   instance; `finish_operation` (`GLGizmoAlignment.cpp:709-718`) then runs
   `GLCanvas3D::do_move`, which writes the offsets back to the model. The
   write-back is `ModelObject::translate_instance`
   (`src/libslic3r/Model.cpp:1930-1935`):
   `instance->set_offset(instance->get_offset() + vector)`.
5. `can_align` (`GLGizmoAlignment.cpp:533-536`) requires at least two
   movable items for a non-parent alignment; `get_items_count`
   (`:721-767`) counts the selected instances in Instance mode and gates
   cross-plate selections only for align-parent (the plate-target branch,
   deferred here).

## Rust destination

`PlaterSession::align_front(objects)` in
`crates/ares-core/src/plater/align.rs`, sharing the selection preparation
with `center_objects` in `crates/ares-core/src/plater/center.rs` (one
selection-to-instances helper, no parallel path):

- The selection is a set of object indices; duplicates collapse. Every
  listed object must exist and have at least one instance, and every
  selected instance must sit on one plate (the multi-object Center
  constraint); a cross-plate selection is rejected here and deferred
  (below).
- At least two selected instances are required (the `can_align`
  predicate, `GLGizmoAlignment.cpp:533-536`); fewer is rejected, matching
  the disabled menu item.
- `reference_y_min` is the minimum `bbox.min.y` over every selected
  instance (`crates/ares-core/src/plater/selection.rs:184`, the
  `instance_box_in_frame` counterpart). Each instance shifts by
  `(0, reference_y_min - own bbox.min.y, 0)` through `selection::translate`
  (`selection.rs:20`, the `Selection::translate` counterpart) when the
  shift magnitude exceeds `1e-6` (`GLGizmoAlignment.cpp:437-439`); X and Z
  are unchanged, and the instance attaining the reference does not move.

The WASM `PlaterSession` binding adds an `alignFront` method beside
`centerObjects`; the worker protocol carries the object list, the public
TypeScript declaration exposes it, and the web multi-selection menu's
"Align front" item calls it through the session state layer, which
refreshes the scene from the returned layout like the other instance edits.

## Oracle and tests

The standalone oracle is `tools/chain-probe/align-front.cpp`. It loads a
3MF through `Model::read_from_archive`, enumerates every object's instance
bounding box, applies the per-instance Y displacement to the instances
attaining a non-minimum front, stores the result with `store_bbs_3mf`,
reloads it, and slices the whole model through `Print`. A `control` mode
stores and slices without the action.

The fixture is script-generated from the tracked single-object Center
fixture by `tools/chain-probe/align-front-fixture.py` (a second cut-prism
object at (180, 80, 6) on the same plate, so the X spans stay disjoint
before and after the align), and the committed fixture
`tests/parity/planar-cut/align-front-two-objects.3mf` is that archive's
Native resave: loaded and stored by Native through `store_bbs_3mf` (the
writer GUI Save Project uses), the saved build items read
`objectid=2 … 80 50 6` and `objectid=4 … 200 80 6`, printable — the state
the GUI saves with two objects moved on one plate (Object Manipulation
positions (80, 50, 6) and (200, 80, 6)). Probe-verified: loading the resave
reproduces the generated archive's model exactly (same instance offsets,
meshes and bed bounds), and both forms align by the same per-instance
displacements ((0, 0, 0) and (0, -30, 0), reference front y = 43). The
parity tests drive the public web session, align both objects through
`alignFront`, and compare the instance matrices and the whole G-code
against the probe in both official and seeded lanes.

## Deferred scope

- The remaining Align/Distribute items: Align left/right/back/top/bottom,
  the three center aligns, and Distribute X/Y/Z
  (`GUI_Factories.cpp:2445-2459` → `align_to_center` / `distribute_*` in
  `GLGizmoAlignment.cpp`) — each a narrow slice on this seam.
- Align-to-parent (plate or instance target, the `align_parent` branches
  `GLGizmoAlignment.cpp:147-181`, `:285-326`) and object-coordinate-system
  alignment (`reference_basis`, `:585-592`).
- Parts/volume-mode alignment and cut-object parts (the
  `is_parts_selection` branches, `GLGizmoAlignment.cpp:185-409`,
  `:621-655`), including the multi-volume menu branch
  (`GUI_Factories.cpp:2255`).
- Cross-plate selections; this slice requires one plate.
- Multi-object Drop (selection-level `min_z` across objects).
- GUI snapshots, selection and notification work around the action.
