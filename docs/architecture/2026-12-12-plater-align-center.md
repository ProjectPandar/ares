# Native plater Align left-right center and Align front-back center for a multi-object selection

This specification ports the model-data behavior behind OrcaSlicer's
"Align left-right center" (X) and "Align front-back center" (Y) items of
the Align/Distribute submenu for a whole-instance multi-object
selection: every selected instance shifts on one axis so its
bounding-box center lands on the selection (union) bounding-box center
on that axis. The source boundary is OrcaSlicer v2.5.0 at
`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`. It is the next slice of the
Align/Distribute submenu after Align left/right
(`2026-12-12-plater-align-left-right.md`): upstream routes `CENTER_X`
and `CENTER_Y` through the one `align_to_center` function, so the Rust
destination remains the one align operation taking the type, extended
from `X_MIN`/`X_MAX`/`Y_MIN`/`Y_MAX` with `CENTER_X`/`CENTER_Y`. The
reference and per-instance coordinate switch from extrema to bbox
centers, and the center path has no `1e-6` displacement gate (the
extremum types keep theirs). The Z aligns and Distribute stay deferred;
only the two in-plane center types are ported here.

## Upstream boundary

The Align/Distribute submenu is
`MenuFactory::append_menu_item_align_distribute`
(`GUI_Factories.cpp:2420-2476`): a `run` lambda dispatching to
`GLGizmoAlignment::align_objects` / `distribute_objects` (`:2429-2435`),
the item table with "Align left-right center (X)" =
`AlignType::CENTER_X` (`:2450`, between Align left `:2449` and Align
right `:2451`) and "Align front-back center (Y)" =
`AlignType::CENTER_Y` (`:2454`, between Align front `:2453` and Align
back `:2455`), and per-item enable predicates through `can_align` /
`can_distribute` (`:2423-2428`). Besides the object menu (`:1767`) and
the part/instance menus (`:1825`, `:1850`, `:1876`) it is appended in
`MenuFactory::multi_selection_menu()`: the whole-object branch (`:2229`,
beside Center `:2224`) and the multi-volume branch (`:2255`). The menu
constructs the helper on the View3D canvas with object coordinate
system off, so alignments use the world axes.

1. `GLGizmoAlignment::align_objects(AlignType::CENTER_X)` and
   `align_objects(AlignType::CENTER_Y)`
   (`src/slic3r/GUI/Gizmos/GLGizmoAlignment.cpp:57-76`, cases `:64-65`) →
   `align_to_center` (`:136-228`; `operation_name` is `"X Center"` /
   `"Y Center"` at `:138-139`).
2. The whole-instance objects branch is taken when the selection is not
   a single-instance parts selection (`is_parts_selection(false)`); the
   parts branches are deferred here. In that branch (`:207-228`),
   `get_selected_objects_info` enumerates every selected (object,
   instance) with its world bbox and yields the union box;
   `selection_center = get_current_coord(operation_name, big_bb)`
   (`:211`) is `big_bb.center().x()` for X Center / `.y()` for Y Center
   (`get_current_coord` `:544-568`, center cases `:559-562`). Each
   instance then moves by
   `generate_displacement(operation_name, selection_center -
   get_current_coord(operation_name, own_bbox))` (`:221-223`), applied
   via `apply_transformation` =
   `Selection::translate(object_idx, instance_idx, displacement)`
   (`src/slic3r/GUI/Selection.cpp:1758-1772`), which adds the
   displacement to every GLVolume instance offset of that instance;
   finishing the operation runs `GLCanvas3D::do_move`, which writes the
   offsets back to the model. Unlike `align_objects_generic`
   (`:437-439`), this branch has no displacement gate: every instance
   is translated by exactly `selection_center - own center` on the
   axis. The write-back is `ModelObject::translate_instance`
   (`src/libslic3r/Model.cpp:1930-1935`):
   `instance->set_offset(instance->get_offset() + vector)`.
3. `can_align` requires at least two movable items for a non-parent
   alignment.

## Rust destination

The one align operation on `PlaterSession` in
`crates/ares-core/src/plater/align.rs` taking the align type gains the
`CENTER_X` / `CENTER_Y` values of the upstream `AlignType` beside
`X_MIN` / `X_MAX` / `Y_MIN` / `Y_MAX`; there is no second align
function. The per-type difference is the axis (X or Y), the coordinate
read (`bbox.min`, `bbox.max`, or `bbox.center()` on that axis), and the
reference reduction (minimum, maximum, or the union bbox center):
extremum types reduce the per-instance coordinates, center types take
the center of the union box. Both upstream functions are cited at that
branch (`align_objects_generic` objects branch `:411-443` for the
extremum types, `align_to_center` `:207-228` for the center types).

- The selection is a set of object indices; duplicates collapse. Every
  listed object must exist and have at least one instance, and every
  selected instance must sit on one plate (the multi-object Center
  constraint shared with the extremum aligns); a cross-plate selection
  is rejected here and deferred (below).
- At least two selected instances are required (the `can_align`
  predicate); fewer is rejected, matching the disabled menu item.
- `reference` is the union bbox center on the axis for the center
  types: `(min over instances of bbox.min + max over instances of
  bbox.max) / 2` on that axis. Each instance shifts by
  `(reference - own bbox center, 0, 0)` or `(0, reference - own bbox
  center, 0)` through `selection::translate` (the
  `Selection::translate` counterpart), unconditionally — no `1e-6`
  gate on the center types. The other axis and Z are unchanged; unlike
  the extremum aligns, in general every instance moves. The extremum
  types keep their exact current behavior, including the `1e-6` gate,
  through the same operation.

The WASM `PlaterSession` binding keeps its one align method carrying
the type, with the two new type codes for the centers; the worker
protocol carries the type with the object list, the public TypeScript
declaration exposes it, and the web multi-selection menu's "Align
left-right center" and "Align front-back center" items call it through
the session state layer beside the extremum items, in upstream order
(left/center/right, front/center/back), refreshing the scene from the
returned layout like the other instance edits.

## Oracle and tests

The standalone oracle is `tools/chain-probe/align-center.cpp`. It loads
a 3MF through `Model::read_from_archive`, enumerates every object's
instance bounding box, applies the per-instance center displacement
for the requested mode (center-x or center-y), stores the result with
`store_bbs_3mf`, reloads it, and slices the whole model through
`Print`. A `control` mode stores and slices without the action.

The fixture is the committed Align front fixture
`tests/parity/planar-cut/align-front-two-objects.3mf`: two cut-prism
objects on one plate, instance offsets (60, 50, 6) and (180, 80, 6),
bbox centers (80, 50) and (200, 80), selection bbox center (140, 65).
The expected outcomes are selection center x = 140 with object 0
displaced (+60, 0, 0) and object 1 (-60, 0, 0) for Align left-right
center, and selection center y = 65 with object 0 displaced (0, +15, 0)
and object 1 (0, -15, 0) for Align front-back center. The parity tests
drive the public web session, align both objects through the
type-carrying binding with the center types, and compare the instance
matrices and the whole G-code against the probe in both official and
seeded lanes; the Align front/back/left/right tests keep passing
through the same binding with the extremum types.

## Deferred scope

- The remaining Align/Distribute items: Align bottom/top center
  (`CENTER_Z`, `align_to_center` with a Z displacement that the GUI
  re-drops through `do_move` auto-drop), Align bottom/top
  (`Z_MIN`/`Z_MAX`) and Distribute X/Y/Z (`distribute_objects`) —
  each a narrow slice on this seam. Only `CENTER_X` and `CENTER_Y` are
  ported here.
- Align-to-parent (plate or instance target, the `align_parent`
  branches) and object-coordinate-system alignment
  (`reference_basis`).
- Parts/volume-mode alignment and cut-object parts (the
  `is_parts_selection` branches), including the multi-volume menu
  branch (`GUI_Factories.cpp:2255`).
- Cross-plate selections; this slice requires one plate.
- GUI snapshots, selection and notification work around the action.
