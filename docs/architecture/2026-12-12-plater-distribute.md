# Native plater Distribute left-right and Distribute front-back for a multi-object selection

This specification ports the model-data behavior behind OrcaSlicer's
"Distribute left-right" (X) and "Distribute front-back" (Y) items of
the Align/Distribute submenu for a whole-instance multi-object
selection: the selected instances are sorted by their bounding-box
center on one axis, the two endpoint instances keep their centers,
and every interior instance shifts on that axis so the centers are
equally spaced between the endpoints. The source boundary is
OrcaSlicer v2.5.0 at `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`. It is
the next slice of the Align/Distribute submenu after the Align
left-right center / front-back center slice
(`2026-12-12-plater-align-center.md`): upstream routes
`DISTRIBUTE_X` and `DISTRIBUTE_Y` through the one
`distribute_objects_generic` function — a different dispatch from
`align_objects`, so the Rust destination is a distribute operation
beside `align` in the same module, carrying its own type. The
spacing arithmetic is ported 1:1 from the whole-instance objects
branch. Distribute Z and the Z aligns stay deferred; only the two
in-plane distribute types are ported here.

## Upstream boundary

The Align/Distribute submenu is
`MenuFactory::append_menu_item_align_distribute`
(`GUI_Factories.cpp:2420-2476`): a `run` lambda dispatching to
`GLGizmoAlignment::align_objects` / `distribute_objects` (`:2429-2435`),
the item table with "Distribute left-right (X)" =
`AlignType::DISTRIBUTE_X` (`:2445`) and "Distribute front-back (Y)" =
`AlignType::DISTRIBUTE_Y` (`:2446`) as its first two items, and
per-item enable predicates through `can_align` / `can_distribute`
(`:2423-2428`). Besides the object menu (`:1767`) and the
part/instance menus (`:1825`, `:1850`, `:1876`) it is appended in
`MenuFactory::multi_selection_menu()`: the whole-object branch
(`:2229`, beside Center `:2224`) and the multi-volume branch
(`:2255`). The menu constructs the helper on the View3D canvas with
object coordinate system off, so distributes use the world axes.

1. `GLGizmoAlignment::distribute_objects(AlignType::DISTRIBUTE_X)` and
   `distribute_objects(AlignType::DISTRIBUTE_Y)`
   (`src/slic3r/GUI/Gizmos/GLGizmoAlignment.cpp:78-94`, gated by
   `can_distribute` at `:80-82`; cases `:85-88`) →
   `distribute_x` (`:258-266`, coordinate `obj.center.x()`, axis 0) /
   `distribute_y` (`:249-257`, coordinate `obj.center.y()`, axis 1) →
   `distribute_objects_generic` (`:447-531`).
2. The whole-instance objects branch is taken when the selection is
   not a single-instance parts selection (`is_parts_selection(false)`);
   the parts branch is deferred here. In that branch (`:498-531`),
   `get_selected_objects_info` (`:594-619`) enumerates every selected
   (object, instance) with its world bbox from `instance_box_in_frame`
   (`:33-44`) and `ObjectInfo.center = bbox.center()`; fewer than
   three entries returns false (`:500`). The entries are sorted by
   the axis center (`:508-511`); `min_coord` / `max_coord` are the
   first / last sorted centers and
   `interval = (max_coord - min_coord) / (n - 1)` (`:513-516`). Only
   interior entries move (`i = 1 .. n-2`, `:517`): each shifts by
   `min_coord + i * interval - own center` on the axis when the
   offset exceeds `1e-6` (`:518-526`), applied via
   `apply_transformation` (`:704-707`) =
   `Selection::translate(object_idx, instance_idx, displacement)`
   (`src/slic3r/GUI/Selection.cpp:1758-1772`), then
   `finish_operation` runs `GLCanvas3D::do_move`, which writes the
   offsets back to the model. The endpoints are never translated.
   The write-back is `ModelObject::translate_instance`
   (`src/libslic3r/Model.cpp:1930-1935`):
   `instance->set_offset(instance->get_offset() + vector)`. The sort
   is upstream `std::sort` with a `<` comparator on the axis center
   (`:508-511`), which is unstable: entries with tied centers have
   unspecified relative order, and because targets are positional
   (`min_coord + i * interval`) tied interior entries may exchange
   displacements upstream. The Rust port sorts stably by
   `f64::total_cmp`, preserving selection order for ties — one valid
   outcome of the upstream sort; the fixtures use distinct centers,
   so no test depends on tie order.
3. `can_distribute` requires at least three movable items
   (`:538-542`).
4. There is no plate constraint on distribute. `can_distribute`
   counts through `get_items_count(type, false)` (`:719-764`):
   besides the Instance-mode requirement (`:734-735`) and the count
   itself (`:761-763`), the only same-plate check sits in the
   `align_parent` branch (`:752-761`, "All selected objects must be
   on the same plate"), which distribute never takes
   (`align_parent` is false for every distribute — `distribute_z`
   aside, the Z items are deferred). `distribute_objects_generic`
   likewise has no plate check (`:498-531`), so a selection
   spanning plates distributes as one set.
5. An instance with no model-part volume is not rejected upstream:
   `instance_box_in_frame` merges only model parts (`:33-44`) into
   the default `BoundingBoxf3` (min = max = zero,
   `src/libslic3r/BoundingBox.hpp:24`), so its `ObjectInfo.center`
   (`GLGizmoAlignment.hpp:34-42`) is the origin, and
   `get_selected_objects_info` (`:594-619`) imposes no rejection.

## Rust destination

A distribute operation on `PlaterSession` in
`crates/ares-core/src/plater/align.rs`, beside `align`, taking the
distribute type (`DistributeType::X` / `DistributeType::Y`, the
ported values of the upstream `DISTRIBUTE_X` / `DISTRIBUTE_Y`),
mirroring the upstream dispatch split between `align_objects` and
`distribute_objects`. The whole-instance branch is cited at the
spacing arithmetic (`distribute_objects_generic` `:498-531`).

- The selection is a set of object indices; duplicates collapse.
  Every listed object must exist and have at least one instance.
  There is no plate constraint (upstream boundary 4): a selection
  spanning plates distributes as one set.
- At least three selected instances are required (the
  `can_distribute` predicate); fewer is rejected, matching the
  disabled menu item.
- Each instance's coordinate is its model-part bbox center on the
  axis, read through `selection::instance_bounding_box` (the
  counterpart of `instance_box_in_frame`). An instance with no
  model-part volume keeps the upstream empty-box center, the
  origin (boundary 5): the empty box (`f64::MAX` / `f64::MIN` per
  axis) midpoints to 0.0, so no rejection is ported. The instances
  are sorted ascending by that center (stable `total_cmp`; see the
  tie note in boundary 2); `interval` is
  `(last center - first center) / (n - 1)`. Interior instance `i`
  (sorted order) shifts by `first + i * interval - own center` on
  the axis through `selection::translate` (the
  `Selection::translate` counterpart) when the shift exceeds the
  same `1e-6` displacement threshold the extremum aligns use
  (`:522`). The endpoints and the other axis and Z are unchanged;
  the aligns keep their exact current behavior.

The WASM `PlaterSession` binding gains one typed distribute method
carrying the type (code 0 = `DistributeType::X`, 1 =
`DistributeType::Y`); the worker protocol carries the type with the
object list, the public TypeScript declaration exposes it, and the
web multi-selection menu's "Distribute left-right" and "Distribute
front-back" items call it through the session state layer above the
align items, in upstream order, enabled for a whole-object selection
holding at least three instances and disabled while slicing,
refreshing the scene from the returned layout like the other
instance edits.

## Oracle and tests

The standalone oracle is `tools/chain-probe/distribute.cpp`. It loads
a 3MF through `Model::read_from_archive`, enumerates every object's
instance bounding box, sorts the instances by bbox center on the
mode's axis, and moves only the interior instances to their equally
spaced targets for the requested mode (distribute-x or
distribute-y), stores the result with `store_bbs_3mf`, reloads it,
and slices the whole model through `Print`. A `control` mode stores
and slices without the action.

The fixture is `tests/parity/planar-cut/distribute-three-objects.3mf`
(generated from `tests/parity/planar-cut/center-offcenter.3mf` by
`tools/chain-probe/distribute-fixture.py`): three identical
cut-prism objects on one plate, instance offsets (60, 50, 6),
(90, 95, 6) and (180, 110, 6), bbox centers (80, 50), (110, 95) and
(200, 110). The expected outcomes are interval 60 with the interior
object displaced (+30, 0, 0) and the endpoints untouched for
Distribute left-right, and interval 30 with the interior object
displaced (0, -15, 0) and the endpoints untouched for Distribute
front-back. The parity tests drive the public web session,
distribute all three objects through the typed binding, and compare
the instance matrices and the whole G-code against the probe in
both official and seeded lanes; the align tests keep passing through
the existing binding.

A second fixture, `tests/parity/planar-cut/distribute-three-objects-two-plates.3mf`
(same generator: the same three objects and offsets, with the third
object's `model_instance` moved into a second `<plate>` with
`plater_id` 2 in `Metadata/model_settings.config`), witnesses the
cross-plate behavior of boundary 4: the probe distributes all three
entries as one selection in both lanes (Native first), and the web
session asserts the plate split (first two objects on plate 1, the
third on plate 2) and that the distributed matrices match the probe
receipts. Whole G-code is not compared for these cross-plate cells:
the probe slices the whole model as one plate (`store_project`
builds a single `PlateData`, and `slice_whole` runs `Print` over
every object), while the web session slices per plate, so the two
G-codes are different artifacts by construction. Matrix equality
here plus the single-plate G-code cells cover the toolpath
consequence; a per-plate probe slicing mode is deferred (below).

## Deferred scope

- The Z items of the submenu: Distribute top-bottom (`DISTRIBUTE_Z`)
  and Align bottom/top center (`CENTER_Z`) / bottom / top
  (`Z_MIN` / `Z_MAX`) with a Z displacement that the GUI re-drops
  through `do_move` auto-drop — each a narrow slice on this seam.
  Only `DISTRIBUTE_X` and `DISTRIBUTE_Y` are ported here.
- Parts/volume-mode distribute and align (the `is_parts_selection`
  branches, including the endpoint-width target arithmetic of the
  parts distribute branch at `:450-497`) and cut-object parts,
  including the multi-volume menu branch (`GUI_Factories.cpp:2255`).
- Align-to-parent (plate or instance target, the `align_parent`
  branches) and object-coordinate-system alignment
  (`reference_basis`).
- Single-object distribute (reachable only with a multi-instance
  selection, since `can_distribute` requires at least three items).
- Per-plate G-code oracle slicing for cross-plate selections (the
  probe slices the whole model as one plate); cross-plate
  distribution itself is ported and matrix-witnessed above.
- GUI snapshots, selection and notification work around the action.
