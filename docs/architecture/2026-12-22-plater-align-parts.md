# Parts-mode Align and Distribute

This specification ports the parts-selection branches of OrcaSlicer's
Align/Distribute submenu (`GLGizmoAlignment`, `src/slic3r/GUI/Gizmos/GLGizmoAlignment.cpp`):
align selected model parts or volumes of one object instance to each other, to their
parent object's model-part box, and distribute three or more parts along an axis.
The source boundary is OrcaSlicer v2.5.0 at `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

## Upstream boundary

- `world_to_frame` (`:25-31`) maps into an axis frame; the menu constructs the helper with
  object coordinate systems off, so the parts paths use the identity basis here.
  `instance_box_in_frame` (`:33-44`) merges the convex-hull boxes of every `MODEL_PART`
  under `to_frame * instance_matrix * volume_matrix`; `volume_box_in_frame` (`:46-49`)
  is the convex-hull bounding box of one volume's `world_matrix()`.
- `is_parts_selection(align_parent)` (`:627-633`) requires exactly one selected object and
  one selected instance, and for `align_parent` additionally requires Volume selection
  mode. `get_selected_part_volumes` (`:635-651`) returns no volumes for a cut object
  (`ModelObject::is_cut()`, `Model.hpp:577`), skips volumes without a positive index, and
  keeps all selected volumes in Volume mode or only `MODEL_PART` volumes in Instance mode.
  Moving parts leaves modifiers, negative volumes and support blockers in place in Instance
  mode (`:644-650`).
- `get_items_box` (`:653-662`) unions the selected part volume boxes. `get_parent_box`
  (`:666-670`) for a parts selection returns `instance_box_in_frame(..., convex_hull=true)`
  of the parent object, i.e. the parent object's model-part box, not the plate box.
- `get_items_count` (`:727-730`) returns the selected part count in the parts branch,
  refusing a cut object with "Parts of a cut object cannot be moved"; `can_align`
  (`:533-536`) needs at least one part for parent alignment and two for selection
  alignment, and `can_distribute` (`:538-542`) needs at least three. The parts branch
  returns before the Instance-mode, Auto-Drop and same-plate checks (`:732-764`), so Z
  aligns/distributes are allowed and no plate constraint applies. Z still moves parts
  without `do_move`'s Auto-Drop re-grounding because parts operations pass
  `force_volume_move=true` and `finish_operation` synchronizes unselected copies.
- Center alignment (`align_to_center` `:136-228`):
  - Parent parts branch (`:146-163`): the reference is the parent box center on the type's
    axis; the current coordinate is the selected-parts union box center; one shared
    displacement aligns the union center to the parent and every selected part is translated
    unconditionally (no `1e-6` gate).
  - Selection parts branch (`:184-206`): the reference is the selected-parts union box
    center; each selected part's own box center is moved to that reference on the axis,
    unconditionally.
- Extremum alignment (`align_objects_generic` `:277-445`):
  - Parent parts branch (`:284-306`): reference is the parent box extremum; current is the
    selected-parts union box extremum; one shared displacement is applied to every selected
    part when its norm exceeds `1e-6`.
  - Selection parts branch (`:329-425`): the reference is the selection extremum (min for
    `*_MIN`, max for `*_MAX`) of each selected part's box coordinate; each selected part
    moves by `reference - own_coord` on the axis when the norm exceeds `1e-6` (`:437-439`).
- Distribution (`distribute_objects_generic` `:447-531`): the parts branch (`:450-497`)
  requires at least three selected volumes, sorts them ascending by box center on the
  axis, takes the axis extents (`left_width` from the first sorted volume, `right_width`
  from the last), and computes `min_center = selection_bbox.min + left_width/2`,
  `max_center = selection_bbox.max - right_width/2`,
  `interval = (max_center - min_center)/(n-1)`. Only interior entries move to
  `min_center + i*interval` on the axis when `abs(offset) > 1e-6`.
- Part translation (`Selection::translate(object, instance, volume, displacement, local)`,
  `Selection.cpp:1774-1789`): with `local=false`, the world displacement is converted by
  `instance_transformation.get_matrix_no_offset().inverse() * displacement` and added to
  the volume offset. `finish_operation(true)` calls `synchronize_unselected_volumes`
  (`Selection.cpp:3101-3124`) and `GLCanvas3D::do_move(..., force_volume_move=true)`
  (`GLCanvas3D.cpp:5681-5760`), which writes the volume transform to the shared `ModelVolume`
  and notifies every instance of the object (`:5716-5731`).

## Ares destination

- `crates/ares-core/src/plater/align/parts.rs` implements `PlaterSession::align_parts`
  and `PlaterSession::distribute_parts` plus `PartsSelectionMode` (`Instance` / `Volume`).
  The operations take one `(object, instance)`, selected volume indices, and the
  align/distribute type. `AlignParent::Selection` is align_parent=false;
  `AlignParent::Plate` selects the upstream parts-parent branch (parent object's model-part
  box) and requires `Volume` selection mode, since upstream `is_parts_selection(true)`
  rejects Instance mode.
- Volume boxes come from the mesh vertices under `instance.then(volume.transform())`
  (equal to the transformed convex hull box because linear extrema are attained at mesh
  vertices), and the parent box is the existing model-part `instance_bounding_box` helper.
- `Project::translate_volume` (project/domain/plater_edits.rs) applies the upstream
  local-offset conversion and updates the volume transform translation; the object's
  volumes are shared across instances, so no stale per-instance copies exist
  (`synchronize_unselected_volumes` equivalent). Successful parts edits mark the object as
  volume-edited so session slicing reloads the whole edited object from `PlaterEdits`.
  All instances of the object are notified to the plate list like `do_move`'s parts branch.
- `ProjectObject::is_cut` exposes `cut_identity.is_some()` for the cut-object refusal.
- Gates mirror upstream: invalid object/instance/volume indices and cut objects return
  `SliceError::InvalidInput`; selection align needs 2 parts, parent align 1, distribution
  3; Auto-Drop and plate constraints do not gate parts operations. `PartsSelectionMode::Instance`
  filters out non-`MODEL_PART` volumes, `Volume` mode includes every selected volume.

## Oracle and tests

Native-backed parity tests in `crates/ares-cli/tests/orca_parity/plater_align_parts.rs`
use `split-disconnected.3mf` with the second and third disconnected prisms offset in
X/Y/Z and `split_to_parts`, giving one three-part object with distinct centers and
non-overlapping rows. They exercise selection center align, extremum align including
parent mode, Z align with Auto-Drop on, X distribution with interior movement, and save
project + `--slice` Native comparison. Gate tests assert the cut-object refusal, the
Instance/Volume mode filter, minimum counts and invalid-index errors.

## Deferred

- Object-coordinate-system `reference_basis` (`:585-592`) when the helper is constructed
  with `object_cs=true`; the menu path uses world axes.
- WASM/web volume-selection UI wiring; no web volume selection exists in this tree yet.
- Snapshots, undo, GUI selection updates, and per-volume snap notification beyond the
  plate-list notification.
- The whole-instance fallback for `align_parent=true` when selection mode is Instance,
  which is not a parts selection upstream; this API is parts-only and refuses it.
