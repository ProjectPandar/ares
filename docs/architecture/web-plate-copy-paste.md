# Web plate copy, cut, paste and group clone

Every `file:line` is at OrcaSlicer v2.5.0 `40ecc66f7` unless noted. Paths are relative to
`src/slic3r/`. This slice ports whole-object copy, cut, paste and clone on the plater session,
including cloning several selected objects as one group. Pasting parts (`Volume` mode) is chain 6.

## Source boundary

- **Keys.** `Shortcuts.cpp:81-83` bind Ctrl+C/X/V (`Copy`, `Cut`, `Paste`) and `:86` binds Ctrl+K
  (`CloneSelected`) on the plater and object list.
- **Menus.** The Edit menu has Cut, Copy, Paste, Delete Selected, Delete All and Clone Selected
  (`GUI/MainFrame.cpp:3231-3256`; the macOS branch repeats the same actions at `:3305-3373`), plus
  Duplicate Current Plate, Select All and Deselect All (`:3258-3262, :3385-3403`). The object menu
  has Clone on the single-object menu only (`GUI/GUI_Factories.cpp:1745-1748, :2375-2385`); the
  multi-selection menu has no Clone item. Clone Selected and Ctrl+K open the Clone dialog for the
  current selection, which may be several objects.
- **Clone dialog.** `Plater::clone_selection` (`GUI/Plater.cpp:22529-22535`) opens `CloneDialog`;
  Cancel closes it. Its OK button (`GUI/CloneDialog.cpp:85-125`) takes the count 1..1000
  (`:45`), copies the selection once (`:104`), pastes it `count` times in a loop (`:105-107`), and
  optionally arranges the current plate when the checkbox is on (`:118-121`, default from
  `auto_arrange`, `AppConfig.cpp:512-513`). It takes the single snapshot `"Selection-clone"`
  (`:102`), the same name as `Selection::clone` (`GUI/Selection.cpp:527-537`), which copies once
  and pastes `numbers` times. Copying leaves the clipboard set, so the next Paste pastes the same
  selection.
- **Cut and paste entry points.** `Plater::cut_selection_to_clipboard` takes the snapshot
  `"Cut Selected Objects"` before copying and erasing (`GUI/Plater.cpp:22497-22503`);
  `Plater::copy_selection_to_clipboard` takes no snapshot (`:22505-22512`);
  `Plater::paste_from_clipboard` takes `"Paste From Clipboard"` and pastes (`:22514-22526`).
  `Selection::cut_to_clipboard` is copy then `erase()` (`GUI/Selection.cpp:2107-2111`);
  `paste_from_clipboard` dispatches on the clipboard's selection mode (`:2164-2186`). The gates
  (`GUI/Plater.cpp:24002-24046`) are: can copy/cut with a non-empty selection; can paste with a
  non-empty clipboard and, for an `Instance` clipboard, an `Instance` selection; can clone with a
  non-empty selection on Prepare (`GUI/MainFrame.cpp:2157-2164`).

### What the clipboard keeps

`Selection::m_clipboard` is an owned `Model` (`GUI/Selection.hpp:113-140`) reached through
`GLVolume` selection only. `Selection::set_model` and `clear` do not reset it
(`GUI/Selection.cpp:176-180,742-796`); only `copy_to_clipboard` resets it (`:2118`). Therefore:

- the clipboard holds deep copies taken at copy time, not references to the source object:
  changing, deleting or undoing the source afterwards does not change what a paste appends;
- opening another project or making a new project does not clear the clipboard, because the
  selection/canvas outlives the model; the clipboard is not part of the model/plate undo snapshot
  (`Utils/UndoRedo.cpp:937-981`), so undo/redo leave it as it is;
- the next successful copy replaces it; a copy refused by the gate leaves the old clipboard.

Stage 1 (`GUI/Selection.cpp:2127-2159`) iterates the selected objects in object-index order
(`m_cache.content` is a `std::map`) and for each makes a fresh clipboard `ModelObject`:

- copied fields: `name`, `input_file`, `config`, SLA support/status/drain fields, `brim_points`,
  `layer_config_ranges`, `layer_height_profile`, `origin_translation`;
- instances: the selected instances in index order (`add_instance(*src)` copies transformation,
  assemble transformation, offset-to-assembly and `printable`, and resets print-volume state to
  `Inside`, `libslic3r/Model.hpp:1569-1576`); the first selected instance is the object's
  placement reference;
- volumes: the selected volumes of the first selected instance, in volume order
  (`add_volume(*src)` copies mesh, name, source, type, transform, config, paint facets and cut
  info; each gets a fresh volume id, `:2145-2158`);
- fresh-object defaults, **not** taken from the source: `module_name` empty, `printable` true,
  `auto_drop` true, `cut_connectors` empty, `cut_id` invalid; names are never changed.

The GUI's object-row selection is whole-object: `Selection::add_object` selects every instance
of the object (`GUI/Selection.cpp:291-313`; `get_volume_idxs_from_object` at `:2212-2223`).
An instance-row selection copies only the selected instances in index order (the
`m_cache.content` object -> selected-instances iteration, `:2127-2159`), holds only those
instances on each clipboard object, and `erase()` (`:1893-1996`) removes only those instances,
deleting the object only when every instance of it was selected. `Volume` mode copy/paste is
deferred here (chain 6).

### Paste placement and plate

`Selection::paste_objects_from_clipboard` (`GUI/Selection.cpp:3293-3362`) reads the clipboard
objects in order, the current plate, and appends each clipboard object with
`Model::add_object(*src)` (`libslic3r/Model.cpp:649-670`): a clone with fresh object, volume,
paint-facet and instance ids; an object whose config lacks `extruder` or has `0` gets `1`.
For each paste (`:3319-3355`):

- `bbox` is `src_object->instance_convex_hull_bounding_box(0)` (model-part convex hull of the
  first instance; equal to the transformed mesh-vertex box). `in_current = plate->intersects(bbox)`
  against the current plate's print volume (`GUI/PartPlate.cpp:5317-5328`): the raw plate shape
  box at its origin widened by `BedEpsilon` (3e-4) in X/Y, with an open bottom (z min -1e10,
  max 1e3), tested strictly.
- `start_point` is `bbox.center()` when in the current plate, else the current plate build
  volume centre (`PartPlate::get_build_volume`, `:5255-5273`, default `use_share=false`: the
  plate shape bbox at its origin expanded by `SceneEpsilon` (1e-4) in all axes, z from 0 to
  printable height); `start_offset` is the source first instance offset when in the current
  plate, else the same build-volume centre.
- With one clipboard object, `point_offset = start_offset - start_point`; `step = bbox size + 1`;
  `empty_cell = get_nearest_empty_cell(start_point.xy, step)`; `displacement =
  (empty_cell.x + point_offset.x, empty_cell.y + point_offset.y, start_offset.z)`.
- With several clipboard objects the group arm computes first `bbox_all` as the union of every
  clipboard object's first-instance box. If `bbox_all.size.x < bbox_all.size.y`, `shift_all =
  (bbox_all.size.x, 0)`, else `(0, bbox_all.size.y)`. At object 0 it searches
  `empty_cell_all = get_nearest_empty_cell(start_point.xy, {bbox0.size.x + 1, bbox0.size.y + 1})`;
  each object `i` gets `instance_shift = src_i.instances[0].offset - src_0.instances[0].offset`
  and `displacement = (shift_all + empty_cell_all + instance_shift).xy` with z =
  `start_offset.z`. Relative source offsets between the group members are therefore kept, and
  the whole group shifts by one group width/depth.
- `get_empty_cells` / `get_nearest_empty_cell` (`GUI/GLCanvas3D.cpp:6240-6304`) use the current
  plate build-volume bbox (`SceneEpsilon` included) and a grid of `step` through the start
  point. The grid keeps the upstream types: the minimum coordinate casts
  `(float - double) / float` from double with `int()`, and the loop limit is
  `double - float / 2` compared with a float; the bed epsilon therefore changes the cell count
  (a 19 mm cube at (110, 110) on a 220 mm bed has a column at x = 210 only with it). The 2D
  hull is the first instance's hull from `ModelObject::convex_hull_2d` with only its z offset
  (`:6257-6262`), in scaled integer points, and each instance rotates that hull by its z
  rotation difference and translates by its scaled XY offset (`:6267-6279`); border points
  count as inside (`Polygon.hpp:73`, `Polygon.cpp:768-775`). Every model instance contributes
  every cell its hull does not contain (the literal per-instance retention at `:6261-6282`),
  sorted by distance to the start point (the start point becomes the bed centre only when both
  coordinates are negative); if none remains, the fallback is the start point plus 5% of the
  larger raw bed side computed in double (`:6295-6304`).
- Every instance of the cloned object is set to the same absolute displacement
  (`inst->set_offset(displacement)`, `:3343-3349`), keeping its rotation/scale/mirror, and its
  assemble transformation is set to the resulting transformation; the offset-to-assembly is
  unchanged. A multi-instance clipboard object therefore stacks its instances in XY.
- After appending, `Plater::changed_objects` (`GUI/Plater.cpp:22339-22364`) grounds each new
  object whose minimum z is at or above `SINKING_Z_THRESHOLD` by `ensure_on_bed()` (default
  `allow_negative_z=false`: shift z by `-min_z`, `libslic3r/Model.cpp:1896-1921`). This is what
  puts an object pasted from another plate back on the bed.
- `paste_objects_into_list` (`GUI/GUI_ObjectList.cpp:1487-1503`) adds each object and calls
  `add_object_to_list`, which notifies the plate list for the object (`:4297-4304`); notification
  scans plates in index order and puts the instance on the first plate its box intersects, else
  the unprintable plate (`GUI/PartPlate.cpp:7253-7379`). Placement searches the current plate's
  build volume, so a pasted object normally lands on the current plate; because notification
  scans from plate 0, an object overlapping plate 0 and the current plate would be put on the
  lower-index plate first. New objects are appended in clipboard order.

### Duplicate group clone

Clone uses the same paste (`GUI/CloneDialog.cpp:104-107`), once per requested copy. Each copy
adds its objects at their source transforms before searching the live model, so later copies see
earlier ones; the per-instance retention above means a later copy can pick the same cell when
another instance does not hold it. `Selection::clone(numbers)` (`GUI/Selection.cpp:527-537`) has
the same copy-once/paste-N shape.

## Ares destination boundary

- **Core, new `plater/clipboard.rs`.** `pub struct Clipboard` (owned stage-1 object snapshots,
  `Default/Clone/Debug`) and session methods over whole-instance selections
  `&[(usize, usize)]` (object, instance):
  - `copy_objects(&self, selection: &[(usize, usize)], clipboard: &mut Clipboard)` (dedup/sort
    by object then instance, validate all before replacing the clipboard; no snapshot);
  - `cut_objects(&mut self, selection: &[(usize, usize)], clipboard: &mut Clipboard)` (call
    `copy_objects`, then `delete_selection`);
  - `delete_selection(&mut self, selection: &[(usize, usize)])` (remove the selected instances
    highest index first; an object all of whose instances are selected is deleted as a whole,
    like `erase()`/`delete_from_model_and_list`);
  - `paste_objects(&mut self, clipboard: &Clipboard)` (the shared paste above, error when the
    clipboard is empty);
  - `clone_objects(&mut self, selection: &[(usize, usize)], count: u32,
    arrange: Option<ArrangeSettings>, clipboard: &mut Clipboard)` (count 1..=1000, copy once,
    paste `count` times through `paste_objects`, optional current-plate arrange).
  The existing single-object `clone_object` API is replaced by these; clone and paste share the
  one paste implementation. `InvalidInput` for an empty/invalid selection, an empty clipboard,
  an invalid count or a missing object/instance. Paste notifies every instance of a pasted
  object to the plate list, as the accepted clone implementation did; upstream
  `paste_objects_into_list` notifies instance 0 only, so Ares also lists a stacked pasted
  object's other instances on the plate (the saved project still contains every instance once
  the plate lists the object).
- **Core, new `project/domain/clipboard_object.rs`.** `Project::clipboard_object(source,
  instances)` builds the stage-1 snapshot with only the selected instances: clone the source,
  reset `module`, `cut_identity`, `backup_id`, `multi_groove` once here; keep only the selected
  instances in index order, copying transform/assemble and `printable`, and resetting `auto_drop`
  to `true`; copy-time fields stay. `Project::append_clipboard_object` is the stage-2 paste:
  fresh object id, volume ids and identify ids, default `extruder = 1` when missing/zero, the
  snapshot's assemble state kept until placement assigns it once, appended at the end of the
  model as `Model::add_object` does, so a clipboard survives a project switch and a fresh id
  never reuses a deleted source position.
- **Core, new `plater/clipboard_placement.rs`.** Current-plate build volume from
  `plate_list::plate_box` / `plate_bounds::build_volume` (fixing the old origin-zero bed box for
  plate 2); `PartPlate::intersects` bounds from the raw shape plus origin with `BedEpsilon` and
  an open bottom; bbox helpers for clipboard objects; `get_empty_cells`/
  `get_nearest_empty_cell` over the first-instance integer hull and `clone_sort`'s libstdc++ tie
  order; single/group displacement; per-instance placement and assemble reset; post-paste
  grounding. `plater/clone.rs` and its single-object placement are superseded by these files;
  `plater.rs` exports `Clipboard`.
- **WASM.** New `PlaterClipboard` wrapper (`new`) and session methods `copySelection`,
  `cutSelection`, `deleteSelection`, `pasteClipboard` and `cloneObjects(selection, count,
  arrange, settingsJson, clipboard)` taking flat `(object, instance)` pairs; `settings_json` is
  `Option<String>` so `None` skips arrange; generated `cloneObject` is replaced.
- **WASM, web worker.** One worker-lifetime `PlaterClipboard` stands in for the canvas
  `Selection` clipboard: copying, cutting, pasting and cloning use it, source edits/deletes and
  opening or creating another project leave it intact. Copy returns the unchanged layout without
  dropping plate viewers; the other operations are normal edits.
- **Web state, new `state/clipboard.ts`.** `copyObjects`, `cutObjects`, `pasteClipboard`,
  `cloneObjects`, `deleteSelection`, and selection helpers over `(object, instance)` pairs.
  An object row expands to all its instances; an instance row is that instance only; pairs are
  sorted and deduplicated like the core selection. `deleteSelection` is the one function used
  by both the Edit menu's Delete Selected and ObjectList's Delete/Backspace; it deletes every
  selected instance/copy and an object only when all its copies are selected. Snapshots use the
  upstream names above; copy takes none. Paste/clone refresh the scene for the new objects,
  apply the layout, and select the pasted/cloned objects (as `select_items` does upstream).
  `store.ts` carries `clipboardFilled` for menu/key gates; it is not reset by project load or
  New Project.
- **Web UI.** `Ctrl+C/X/V` on Prepare act on the selected whole instances (`Ctrl+V` only with
  a filled clipboard and an Instance selection); `Ctrl+K` opens the Clone dialog for every
  selected whole instance/object. New `shell/EditMenu.tsx` in the title bar has the upstream
  rows the web can run: Undo, Redo, Cut, Copy, Paste, Delete Selected, Delete All, Clone
  Selected; Duplicate Current Plate, Select All and Deselect All remain unported. Its rows
  mount only while the menu is open and share `FileMenu`'s outside-click/Escape dismissal.
  Delete Selected is disabled while a part/volume row is selected; today a part selection's
  Delete/Backspace is also a no-op, and removing individual volumes (`Selection::erase`'s
  mixed/Volume branches) is deferred with part paste (chain 6). The object menu's single-object
  Clone opens the dialog for that object. The shortcuts dialog lists Cut, Copy, Paste and Clone
  Selected with upstream wording.

## Included and deferred

- **Included:** whole-object copy/cut/paste, multi-object group clone and the existing
  single-object clone through the same copy/paste path, clipboard persistence across source
  changes and project replacement, fresh clipboard defaults, current-plate placement and
  grounding, plate notification, cut/clone/paste undo snapshots, WASM bindings, web keys/menu
  and the group mode of the clone-selection probe.
- **Deferred:** `Volume` mode copy/cut/paste (`paste_volumes_from_clipboard`,
  `Selection.cpp:3224-3291`, chain 6) and deleting selected volume rows (`erase()`'s mixed and
  Volume branches); copying settings and layer ranges in the object list (TODO 329); SLA
  fields (no Ares carrier); Duplicate Current Plate, Select All, Deselect All in the Edit menu;
  the dialog Fill button and mid-loop cancel (existing single-object clone deferrals); a new
  object on a spiral-vase plate gets `wall_loops` 1 etc.
  (`set_vase_mode_related_object_config`, `PartPlate.cpp:7340-7352`), which Ares has nowhere,
  also not on import (TODO 347).
- **Source-derived expectations.** The clone-selection probe extends
  `tools/chain-probe/clone-selection` with `group1`/`group2` for the group clone and
  `paste_after_delete`/`paste_after_cut` for the delete-source and cut-both positions; its
  bed box and empty-cell search follow the upstream `SceneEpsilon`/`BedEpsilon` and grid types.
  Tests write out the fixture boxes/offsets and derive positions from the formulas above,
  except the delete-source and cut-both positions, which come from those probe modes in both
  lanes; new fixtures cover a 19 mm cube whose grid gains the x = 210 column only with the
  build-volume epsilon and two instances with different scales. Every operation saves the
  project and compares Native slicing that file in both lanes with Ares slicing the same file.

## Verification

- **Core** `crates/ares-core/tests/plater_copy_paste.rs`: group clone positions from the
  written-out fixture numbers (`align-front-two-objects.3mf`: 50x14 prisms at (80,50,6) and
  (200,80,6) -> group shift +44 Y, empty cell (80,50), clones at (80,94,6) and (200,124,6));
  single-object copy/paste; selected-instance copy/cut keeps only the chosen instance and cuts
  all copies only when all are selected; `delete_selection` removes selected instances and
  objects only when all their copies are selected; clipboard keeps its copy after source
  change/delete and across a newly loaded session with probe-derived positions; copy replaces
  the clipboard and preserves source order; fresh `auto_drop` true and copied `printable`; cut
  removes selected objects and both-copies; pasted multi-instance object stacks; the 19 mm
  cube fixture pins the build-volume epsilon column and the scaled-instance fixture pins the
  first-instance-only hull; paste on plate 2 of `two-plates.3mf` lands at (374,110,5) on
  plate 2; invalid inputs refused.
- **Parity** `crates/ares-cli/tests/orca_parity/plater_copy_paste.rs`, run in both lanes: each
  operation saves the project, Native slices the saved file, Ares slices the same saved file,
  and the two match; expected positions are asserted separately. The plate-2 parity case adds
  an empty plate to `orca_cli_ender3.3mf`, because pasting onto `two-plates.3mf`'s occupied
  plate 2 lands on its existing cube and Native's G-code path-conflict check rejects that
  overlapping file; the core case keeps the two-plates placement.
- **Browser** `web/e2e/plateCopyPaste.spec.ts`: Ctrl+C/V, Ctrl+X/V, Edit menu Cut/Copy/Paste/
  Clone Selected, group Ctrl+K clone of two objects, one-step undo per paste/cut/clone, copy
  taking no undo step, clipboard surviving a project open, saved project plates, cutting one
  instance of a two-instance object with Ctrl+X/Paste, and Delete Selected from the Edit menu
  and the Delete key removing only the selected instance; extended
  `platerCloneSelection.spec.ts` group cases against the rebuilt probe (`group1`/`group2`).
