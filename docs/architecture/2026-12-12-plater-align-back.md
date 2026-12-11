# Native plater Align back for a multi-object selection

This specification ports the model-data behavior behind OrcaSlicer's
"Align back" (+Y) item of the Align/Distribute submenu for a whole-instance
multi-object selection: every selected instance shifts in Y so its back
(bounding-box maximum Y) lands on the largest back over the selection.
The source boundary is OrcaSlicer v2.5.0 at
`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`. It is the next slice of the
Align/Distribute submenu after Align front (-Y)
(`2026-12-12-plater-align-front.md`): upstream has one shared
`align_objects_generic` path parameterized by the align type, so the
Rust destination is likewise one align operation taking the type, with
Align front becoming the `Y_MIN` call of that operation. Only the two
types already measured here (`Y_MIN`, `Y_MAX`) are ported; the rest of
the submenu stays deferred.

## Upstream boundary

The Align/Distribute submenu is
`MenuFactory::append_menu_item_align_distribute`
(`GUI_Factories.cpp:2420-2476`): a `run` lambda dispatching to
`GLGizmoAlignment::align_objects` / `distribute_objects` (`:2429-2435`), the
item table (`:2443-2460`) with "Align back (+Y)" = `AlignType::Y_MAX`
(`:2455`), and per-item enable predicates through `can_align` /
`can_distribute` (`:2423-2428`). Besides the object menu (`:1767`)
and the part/instance menus (`:1825`, `:1850`, `:1876`) it is appended in
`MenuFactory::multi_selection_menu()`: the whole-object branch (`:2229`,
beside Center `:2224` and Drop `:2225`) and the multi-volume branch
(`:2255`). The menu constructs the helper on the View3D canvas with object
coordinate system off, so alignments use the world axes.

1. `GLGizmoAlignment::align_objects(AlignType::Y_MAX)`
   (`src/slic3r/GUI/Gizmos/GLGizmoAlignment.cpp:57-76`) →
   `align_to_y_max` (`:96-104`) → `align_objects_generic` (`:277-445`)
   with `get_coord = bbox.max.y()` and
   `set_coord: displacement.y() = target - current_max`.
2. The whole-instance branch is taken when the selection is not a
   single-instance parts selection (`is_parts_selection(false)`,
   `:621-627`); the parts branches (`:330-409`) are deferred here.
3. In that branch (`:411-443`), `get_selected_objects_info` (`:594-618`)
   enumerates every selected (object, instance) with its world bounding
   box from `instance_box_in_frame` (`:33-44`): the model-part mesh boxes
   through the instance × volume matrices (identity basis on the menu
   path). `reference_coord` is the maximum `bbox.max.y()` over the
   selection (the operation name carries "Max", `:422-430`); each
   instance whose displacement norm exceeds `1e-6` shifts by
   `(0, reference_coord - own bbox.max.y(), 0)` (`:432-440`) through
   `apply_transformation` (`:704-706`).
4. `apply_transformation` is a per-instance `Selection::translate(object,
   instance, displacement)` (`src/slic3r/GUI/Selection.cpp:1758-1772`),
   which adds the displacement to every GLVolume instance offset of that
   instance; `finish_operation` (`GLGizmoAlignment.cpp:709-718`) then runs
   `GLCanvas3D::do_move`, which writes the offsets back to the model. The
   write-back is `ModelObject::translate_instance`
   (`src/libslic3r/Model.cpp:1923-1935`):
   `instance->set_offset(instance->get_offset() + vector)`.
5. `can_align` (`GLGizmoAlignment.cpp:533-536`) requires at least two
   movable items for a non-parent alignment; `get_items_count`
   (`:721-767`) counts the selected instances in Instance mode and gates
   cross-plate selections only for align-parent (the plate-target branch,
   deferred here).

## Rust destination

One align operation on `PlaterSession` in
`crates/ares-core/src/plater/align.rs` taking the align type
(`Y_MIN` / `Y_MAX`, the two ported values of the upstream `AlignType`),
with `align_front` kept as the `Y_MIN` call so the Align front behavior
and its tests are unchanged. The per-type difference is only the
coordinate read (`bbox.min.y` vs `bbox.max.y`) and the reference
reduction (minimum vs maximum), mirroring `align_to_y_min` /
`align_to_y_max` feeding the one `align_objects_generic`:

- The selection is a set of object indices; duplicates collapse. Every
  listed object must exist and have at least one instance, and every
  selected instance must sit on one plate (the multi-object Center
  constraint shared with Align front); a cross-plate selection is
  rejected here and deferred (below).
- At least two selected instances are required (the `can_align`
  predicate, `GLGizmoAlignment.cpp:533-536`); fewer is rejected, matching
  the disabled menu item.
- `reference` is the extremum of the type's coordinate over every
  selected instance (`crates/ares-core/src/plater/selection.rs:184`, the
  `instance_box_in_frame` counterpart): the smallest `bbox.min.y` for
  `Y_MIN`, the largest `bbox.max.y` for `Y_MAX`. Each instance shifts by
  `(0, reference - own coordinate, 0)` through `selection::translate`
  (`selection.rs:20`, the `Selection::translate` counterpart) when the
  shift magnitude exceeds `1e-6` (`GLGizmoAlignment.cpp:437-439`); X and Z
  are unchanged, and the instance attaining the reference does not move.

The WASM `PlaterSession` binding adds one align method carrying the
type beside `centerObjects`, replacing the Align-front-only binding;
the worker protocol carries the type with the object list, the public
TypeScript declaration exposes it, and the web multi-selection menu's
"Align back" item calls it through the session state layer beside
"Align front", which refreshes the scene from the returned layout like
the other instance edits.

## Oracle and tests

The standalone oracle is `tools/chain-probe/align-back.cpp`. It loads a
3MF through `Model::read_from_archive`, enumerates every object's instance
bounding box, applies the per-instance Y displacement to the instances
not attaining the largest back, stores the result with `store_bbs_3mf`,
reloads it, and slices the whole model through `Print`. A `control` mode
stores and slices without the action.

The fixture is the committed Align front fixture
`tests/parity/planar-cut/align-front-two-objects.3mf`: two cut-prism
objects on one plate, instance offsets (60, 50, 6) and (180, 80, 6), so
object 0 spans y 43..57 and object 1 spans y 73..87 with disjoint X spans
before and after the align. The expected align-back outcome is reference
back y = 87, object 0 displaced (0, +30, 0), object 1 displaced (0, 0, 0).
The parity tests drive the public web session, align both objects
through the type-carrying binding with the back type, and compare the
instance matrices and the whole G-code against the probe in both
official and seeded lanes; the Align front tests keep passing through
the same binding with the front type.

## Deferred scope

- The remaining Align/Distribute items: Align left/right/top/bottom,
  the three center aligns, and Distribute X/Y/Z
  (`GUI_Factories.cpp:2445-2459` → `align_to_center` / `distribute_*` in
  `GLGizmoAlignment.cpp`) — each a narrow slice on this seam. Only
  `Y_MIN` and `Y_MAX` are ported here.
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
