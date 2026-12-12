# Native plater Align left and Align right for a multi-object selection

This specification ports the model-data behavior behind OrcaSlicer's
"Align left" (-X) and "Align right" (+X) items of the Align/Distribute
submenu for a whole-instance multi-object selection: every selected
instance shifts in X so its left (bounding-box minimum X) lands on the
smallest left over the selection, or its right (bounding-box maximum X)
lands on the largest right. The source boundary is OrcaSlicer v2.5.0 at
`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`. It is the next slice of the
Align/Distribute submenu after Align back (+Y)
(`2026-12-12-plater-align-back.md`): upstream has one shared
`align_objects_generic` path parameterized by the align type and axis,
so the Rust destination remains the one align operation taking the type,
extended from `Y_MIN`/`Y_MAX` with `X_MIN`/`X_MAX`. The center aligns use
the different `align_to_center` path and Distribute the
`distribute_*_generic` paths, so they stay deferred; only the four
measured types (`X_MIN`, `X_MAX`, `Y_MIN`, `Y_MAX`) are ported.

## Upstream boundary

The Align/Distribute submenu is
`MenuFactory::append_menu_item_align_distribute`
(`GUI_Factories.cpp:2420-2476`): a `run` lambda dispatching to
`GLGizmoAlignment::align_objects` / `distribute_objects` (`:2429-2435`), the
item table (`:2443-2460`) with "Align left (-X)" = `AlignType::X_MIN`
(`:2449`) and "Align right (+X)" = `AlignType::X_MAX` (`:2451`), flanking
"Align left-right center" (`:2450`), and per-item enable predicates
through `can_align` / `can_distribute` (`:2423-2428`). Besides the object
menu (`:1767`) and the part/instance menus (`:1825`, `:1850`, `:1876`) it
is appended in `MenuFactory::multi_selection_menu()`: the whole-object
branch (`:2229`, beside Center `:2224` and Drop `:2225`) and the
multi-volume branch (`:2255`). The menu constructs the helper on the
View3D canvas with object coordinate system off, so alignments use the
world axes; aligning in X has no extra condition beyond `can_align`
(`:2474`).

1. `GLGizmoAlignment::align_objects(AlignType::X_MIN)` and
   `align_objects(AlignType::X_MAX)`
   (`src/slic3r/GUI/Gizmos/GLGizmoAlignment.cpp:57-76`, cases `:69-70`) →
   `align_to_x_min` (`:126-134`, `get_coord = bbox.min.x()`,
   `set_coord: displacement.x() = target - current_min`) /
   `align_to_x_max` (`:116-124`, `get_coord = bbox.max.x()`,
   `displacement.x() = target - current_max`) → `align_objects_generic`
   (`:277-445`).
2. The whole-instance branch is taken when the selection is not a
   single-instance parts selection (`is_parts_selection(false)`); the
   parts branches are deferred here.
3. In that branch (`:411-443`), `get_selected_objects_info` enumerates
   every selected (object, instance) with its world bounding box from
   `instance_box_in_frame`: the model-part mesh boxes through the
   instance × volume matrices (identity basis on the menu path).
   `reference_coord` is the minimum `bbox.min.x()` over the selection
   for X_MIN (the operation name carries "Min", `:428-430`) or the
   maximum `bbox.max.x()` for X_MAX ("Max", `:422-430`); each instance
   whose displacement norm exceeds `1e-6` shifts by
   `(reference_coord - own coordinate, 0, 0)` (`:432-440`) through
   `apply_transformation`.
4. `apply_transformation` is a per-instance `Selection::translate(object,
   instance, displacement)` (`src/slic3r/GUI/Selection.cpp:1758-1772`),
   which adds the displacement to every GLVolume instance offset of that
   instance; finishing the operation runs `GLCanvas3D::do_move`, which
   writes the offsets back to the model. The write-back is
   `ModelObject::translate_instance` (`src/libslic3r/Model.cpp:1930-1935`):
   `instance->set_offset(instance->get_offset() + vector)`.
5. `can_align` requires at least two movable items for a non-parent
   alignment.

## Rust destination

The one align operation on `PlaterSession` in
`crates/ares-core/src/plater/align.rs` taking the align type gains the
`X_MIN` / `X_MAX` values of the upstream `AlignType` beside `Y_MIN` /
`Y_MAX`; there is no second align function and no per-axis copy of the
loop. The per-type difference is the axis (X or Y), the coordinate read
(`bbox.min` vs `bbox.max` on that axis), and the reference reduction
(minimum vs maximum), mirroring `align_to_x_min` / `align_to_x_max` /
`align_to_y_min` / `align_to_y_max` feeding the one
`align_objects_generic`:

- The selection is a set of object indices; duplicates collapse. Every
  listed object must exist and have at least one instance, and every
  selected instance must sit on one plate (the multi-object Center
  constraint shared with Align front/back); a cross-plate selection is
  rejected here and deferred (below).
- At least two selected instances are required (the `can_align`
  predicate); fewer is rejected, matching the disabled menu item.
- `reference` is the extremum of the type's coordinate over every
  selected instance (`crates/ares-core/src/plater/selection.rs:184`, the
  `instance_box_in_frame` counterpart): the smallest `bbox.min.x` for
  `X_MIN`, the largest `bbox.max.x` for `X_MAX`. Each instance shifts by
  `(reference - own coordinate, 0, 0)` through `selection::translate`
  (the `Selection::translate` counterpart) when the shift magnitude
  exceeds `1e-6`; Y and Z are unchanged, and the instance attaining the
  reference does not move. The Y types keep their exact current
  behavior through the same operation.

The WASM `PlaterSession` binding keeps its one align method carrying
the type, with the two new type codes for left and right; the worker
protocol carries the type with the object list, the public TypeScript
declaration exposes it, and the web multi-selection menu's "Align left"
and "Align right" items call it through the session state layer beside
"Align front" and "Align back", in upstream order, refreshing the scene
from the returned layout like the other instance edits.

## Oracle and tests

The standalone oracle is `tools/chain-probe/align-left-right.cpp`. It
loads a 3MF through `Model::read_from_archive`, enumerates every object's
instance bounding box, applies the per-instance X displacement for the
requested mode (left or right), stores the result with
`store_bbs_3mf`, reloads it, and slices the whole model through `Print`.
A `control` mode stores and slices without the action.

The fixture is the committed Align front fixture
`tests/parity/planar-cut/align-front-two-objects.3mf`: two cut-prism
objects on one plate, instance offsets (60, 50, 6) and (180, 80, 6), so
object 0 spans x 55..105 and object 1 spans x 175..225 with disjoint
Y spans before and after either align. The expected outcomes are
reference left x = 55 with object 0 displaced (0, 0, 0) and object 1
(-120, 0, 0) for Align left, and reference right x = 225 with object 0
displaced (+120, 0, 0) and object 1 (0, 0, 0) for Align right. The
parity tests drive the public web session, align both objects through
the type-carrying binding with the left and right types, and compare
the instance matrices and the whole G-code against the probe in both
official and seeded lanes; the Align front and Align back tests keep
passing through the same binding with the front and back types.

## Deferred scope

- The remaining Align/Distribute items: the three center aligns
  (`align_to_center`) and Distribute X/Y/Z (`distribute_*_generic`),
  plus Align bottom/top (`Z_MIN`/`Z_MAX`) (`GUI_Factories.cpp:2445-2459`)
  — each a narrow slice on this seam. Only `X_MIN`, `X_MAX`, `Y_MIN` and
  `Y_MAX` are ported here.
- Align-to-parent (plate or instance target, the `align_parent` branches)
  and object-coordinate-system alignment (`reference_basis`).
- Parts/volume-mode alignment and cut-object parts (the
  `is_parts_selection` branches), including the multi-volume menu branch
  (`GUI_Factories.cpp:2255`).
- Cross-plate selections; this slice requires one plate.
- GUI snapshots, selection and notification work around the action.
