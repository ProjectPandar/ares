# Native plater Clone selection

> Multi-object clone, clipboard copy/cut/paste and the shared paste implementation are specified
> in [web-plate-copy-paste.md](web-plate-copy-paste.md); they supersede the single-object
> `clone_object`/`cloneObject` API below. The model behaviour, placement and probe witness here
> remain the reference for the single-object arm.

This specification ports the model-data behaviour behind OrcaSlicer's
object-menu **Clone** item: duplicating the selected object `count`
times as new objects, placed at the nearest empty bed cells, with an
optional arrange of the current plate afterwards. The source boundary
is OrcaSlicer v2.5.0 at `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.
Included behaviour is the single-object case (all of the object's
instances, as an object-item selection clones); the deferred behaviour
is listed at the end. Existing Ares scaffolding touched here (the
`added_objects` edits carriage, the arrange job, the split id-minting)
is used as the destination boundary, not as a design to preserve where
it differs from upstream.

## Upstream boundary

Entry: `MenuFactory::append_menu_item_clone` (`GUI_Factories.cpp:2375-2385`),
first item of the object menu (`create_extra_object_menu`, `:1745-1748`),
calls `Plater::clone_selection` (`Plater.cpp:22529-22535`), which opens
the modal `CloneDialog` (`CloneDialog.cpp`). The multi-object and
part menus have no Clone item. `Ctrl+K` (`Shortcuts.cpp:86`) and the
Edit menu reach the same function.

The dialog (`CloneDialog.cpp:44-58`): copy count spin, min 1, max 1000,
initial 1; "Auto arrange plate after cloning" checkbox seeded from the
app-config `auto_arrange` key (`AppConfig.cpp:512-513` sets it `true`
when unset, so the GUI default is checked); Fill / OK / Cancel buttons
(`:74`). Fill (`:79-83`) runs fill-bed instead of cloning and is not
part of this port.

OK (`CloneDialog.cpp:85-125`) takes one undo snapshot
(`take_snapshot("Selection-clone")`, `:102`), copies the selection to
the GUI clipboard once (`Selection::copy_to_clipboard`,
`Selection.cpp:2113-2162`), pastes it `count` times
(`Selection::paste_from_clipboard` → `paste_objects_from_clipboard`
in Instance mode, `Selection.cpp:2164-2186, 3293-3362`), and finally,
when the checkbox is set, arranges the current plate
(`PREPARE_STATE_MENU`, `:118-121`). Cancelling mid-loop undoes to the
one snapshot (`:109-112`).

### What a paste copies

Stage 1 (clipboard, `Selection.cpp:2127-2159`) per selected object:
name, input file, object config, SLA support/drain points, brim
points, layer config ranges, layer height profile and origin
translation are copied; only the selected instances are taken
(`add_instance(*src)`, transformation and instance printable copied,
print-volume state reset to Inside,
`libslic3r/Model.hpp:1569-1576`); only the volumes of the first
selected instance are taken (`add_volume(*src)`: name, source,
mesh, type, transform, config, every paint facet annotation and
per-volume cut info copied, `Model.hpp:1254-1267`). Object-level
`module_name`, `printable`, `auto_drop`, `cut_connectors` and `cut_id`
are **not** taken from the source — the clipboard object is fresh, so
they hold defaults (`""`, `true`, `true`, empty, invalid).

Stage 2 (paste, `Selection.cpp:3322`) appends
`Model::add_object(*clipboard_object)` (`Model.cpp:649-670`):
`ModelObject::new_clone` (`Model.hpp:152-172`) —
`assign_copy` (`Model.cpp:1267-1305`, clipboard fields, deep volume
and instance copies, `cut_connectors` still not copied) then
`assign_new_unique_ids_recursive` (`Model.cpp:1346-1354`): fresh ids
for the object, its config and layer-height profile, per volume its
id, config id and every facet-annotation id (`Model.cpp:3072-3085`),
and per instance its id. A missing or zero object `extruder` config
key is set to 1 (`Model.cpp:653-655`). Names are never changed: clones
keep the source object and volume names verbatim.

### Placement

Per paste (`Selection.cpp:3324-3349`): the clone's step cell is
`GLCanvas3D::get_nearest_empty_cell` (`GLCanvas3D.cpp:6295-6304`)
over the current plate, front of `get_empty_cells` (`:6240-6293`): a
grid of step = first-instance convex-hull bbox size + 1 mm over the
plate build volume, cells kept once per instance whose 2D hull does
not contain the cell centre, sorted by distance to the start point
(the source first-instance bbox centre when it intersects the current
plate, else the build-volume centre); fallback is start + 5% of the
larger bed side. The displacement adds the source offset's carry
(`start_offset − start_point`, first instance) and keeps the first
instance's Z. **Every** instance of the clone receives the same
displacement offset (`:3343-3349`), so a multi-instance source's
instances stack coincident in XY; instance rotation, scale and mirror
survive, and each instance's assemble transformation is reset to its
new transformation. Successive pastes re-search the live model, so
copies take successive nearest free cells.

### Volume mode (deferred)

In Volume selection mode a paste adds volume copies to the selected
instance's object instead of new objects
(`paste_volumes_from_clipboard`, `Selection.cpp:3224-3291`). Web has
no volume selection mode; deferred with it.

## Ares destination boundary

- Core: `PlaterSession::clone_object(object, count, arrange)` in a new
  `plater/clone.rs`, following `printable.rs`'s session-op shape.
  Count outside 1..=1000 is `InvalidInput` (the dialog's bounds);
  a missing object or an object without instances is `InvalidInput`.
- Duplication lives in the project domain (`clone_object.rs` beside
  `split.rs`, whose max+1 id minting and `cut_identity = None`
  precedent it follows): the source `ProjectObject` is cloned whole,
  then `module` cleared, `cut_identity` and `backup_id` cleared (the
  upstream stage-1 resets), a fresh object id (max + 1) and fresh
  volume ids (max + 1…) are minted, instances keep their per-object
  instance ids under the new object id and receive fresh identify ids
  (global max + 1…, the `next_identify_id` rule), with every
  instance's offset replaced by the placement displacement and its
  assemble frame set to the same transform. Mesh sharing keys stay
  the source volumes' (upstream shares the mesh), so the clone volume
  exports against the source's mesh resource. The clone is appended
  to the project; not being a loaded object, it already rides the
  `added_objects` carriage in `PlaterEdits`
  (`session/edit_state.rs`, `domain/plater_edits.rs`) to slicing and
  to the saved project — no new edits field.
- Placement lives in `plater/clone.rs`: the `get_empty_cells` port —
  f32 grid as upstream, per-instance XY convex hulls of the model
  parts (the extreme points are mesh vertices, as
  `selection::instance_bounding_box` already relies on), the
  once-per-non-containing-instance cell retention, distance sort,
  and the +5% fallback. The distance sort (`std::sort` at
  `GLCanvas3D.cpp:6291`) is unstable and its tie order among
  equidistant cells decides the landing cell (the grid always
  passes through the start point, so its neighbours tie
  structurally); the port mirrors the oracle platform's libstdc++
  introsort tie-for-tie. Start point/offset follow
  `Selection.cpp:3328-3341` for the single-plate frame the session
  holds (printable-area bbox; plate origin zero in stored
  coordinates).
- After all copies are appended and registered on their plates
  (`PlateList::notify_instance_update`, as `increase_instances`
  does), the optional arrange runs the existing GUI arrange job over
  the current plate (`ArrangeScope::CurrentPlate` +
  `ArrangeSettings` from the caller, the web settings in use).
- WASM: one session method beside the printable toggles
  (`plater/transform.rs`-family), protocol op `cloneObject` through
  `platerEdit.ts`/`platerSession.ts`.
- Web: object-menu Clone item (single-object menu only, upstream
  parity) opening a dialog in the `CopiesDialog` shell: count input
  1..1000 (initial 1) and the auto-arrange checkbox, default **on**
  (`AppConfig.cpp:512-513`); `Ctrl+K` bound to the same dialog for the
  selected object; the action snapshots once (one undo removes all
  copies, the cancel equivalence) and applies the returned layout;
  disabled while slicing like the other menu items.

## Witnesses

Native oracle: a new `tools/chain-probe/clone-selection` binary in the
printable-auto-drop shape (libslic3r only, JSON receipt with model
JSON before/after/reopened, mesh sha1s, instance matrices, stored
sha1, sliced G-code sha1). It replicates the model-data half:
stage-1 snapshot with the upstream resets, stage-2
`Model::add_object(*snapshot)` per copy, and a port of
`get_nearest_empty_cell` from the cited lines. Fixtures are
Native-resaved from the start (generated through the Native probe
recipe, never hand-written 3MF): single-instance object;
two-instance object; multi-volume object (model part, negative
volume, parameter modifier); painted and per-object-overridden
object. Modes: control, clone ×1, clone ×2, clone of the two-instance
object (pins the stacking quirk: one displacement for every
instance), clone of the multi-volume and painted objects. Each mode
compares, Native probe vs Ares session: object count and verbatim
names, volume types and mesh sha1s, instance matrices (clone offsets
exact), the reopened stored project in the same extracted fields,
and the sliced G-code sha1. The arrange arm is witnessed separately:
the probe-stored cloned project arranged by both CLIs (stored-file
arrange route) must give byte-equal G-code. Web E2E covers the menu,
dialog bounds and default-on checkbox, `Ctrl+K`, one-step undo of a
×2 clone, and the disabled-while-slicing state. Count bounds are witnessed
at the dialog/core-op level (0 refused); no 1000-copy slice.

## Deferred

Multi-object group clone (the `shift_all` arm,
`Selection.cpp:3303-3335`) — no upstream menu item either; volume-mode
clone (`paste_volumes_from_clipboard`); instance-subset clone (a
single instance item); the dialog's Fill button and fill-bed
(`FillBedJob`); the progress display and mid-loop cancel (the web op
is one synchronous edit behind one undo snapshot); clipboard
copy/paste/cut as features; direct-STL `--clone-objects` (landed
separately: load-time, renamed `_1…_n`, bound 512, forced arrange —
a different route, not this op); SLA-only fields with no Ares carrier
(stage-1 SLA points have no `ProjectObject` counterpart and are
simply absent); session paint/filament edit-log entries keyed to the
source object id do not transfer to clone ids (mesh-carried painting
and object-carried config do clone) — recorded here, revisited only
if a witness needs it.
