# Fix Model in the browser app

Source boundary: OrcaSlicer v2.5.5
(`3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a`).

## Upstream repair engine on Linux

The 2.5.5 window does **not** use ADMesh for Fix Model. The menu calls
`ObjectList::fix_through_cgal` (`GUI_ObjectList.cpp:6439-6589`), which calls
`fix_model_with_cgal_gui` (`Utils/FixModelByCgal.cpp:35-111`) on every
selected object/volume. That function calls `ModelVolume::repair`
(`Model.cpp:3042-3059`), which calls `MeshRepair.cpp::repair_mesh` and
`repair_its` (`MeshRepair.cpp:1149-1213`): CGAL polygon-soup topology
analysis, exact cleanup, orientation, shell resolution and constrained
Delaunay hole filling. `MeshRepairStats` reports the counters and
`stats.modified`. ADMesh is only the STL-import path (`TriangleMesh.cpp:95-200`,
`from_stl`), a separate `RepairedMeshErrors` statistics record.
`Project::repair_volumes` in Ares already ports `repair_its` for the CLI
`--repair` route; `keep_painting` is the window/CLI difference (CLI passes
`true`, the window reads the app-config boolean).

## Window rules table

| What | Source lines (v2.5.5) | Rule | Core already has | Missing in Ares |
|---|---|---|---|---|
| **Fix Model** object menu | `GUI_Factories.cpp:1066-1073,1728-1748,1753-1784` | Object menu's Modify submenu (`Split` / `Mesh boolean` / `Fix Model`); `is_mesh=true`, `multi_selection=false`. Always shown for a selected object/instance; enabled by `Plater::can_fix_through_cgal` (`Plater.cpp:15113-15121`): selection resolves to at least one object or volume. Never grey for manifold objects ("A closed mesh may still self-intersect"). Handler `fix_through_cgal()` (`GUI_ObjectList.cpp:6439-6444`) resolves selected object rows to all volumes. | `Project::repair_volumes` (all objects/volumes), `ProjectVolume::repair_mesh`, MeshRepair port | Session selection-scoped method, `keep_painting` flag, failure/unchanged distinction, stats reset, bed settle, notifications, wasm call |
| **Fix Model** part menu | `GUI_Factories.cpp:1886-1909,1728-1748`; `GUI_ObjectList.cpp:565-604` | Part menu's Modify submenu. Enabled when a volume/settings row resolves to a volume; handler repairs **only the selected volume(s)** (`vol_idxs` nonempty), not the whole object. Single volume selection with object selected repairs all volumes of that object (`vol_idxs` empty). | `ProjectVolume::repair_mesh` | Same as above, volume-scoped; volume id/repaint selection behavior |
| **Fix Model** multi-selection | `GUI_Factories.cpp:1425-1431,2220-2290` | Multi-object/instance selection has the direct menu item after Align/Distribute; the multi-volume arm's direct call is commented out but its Modify submenu still contains Fix Model (`append_menu_item_modify` is called with `is_mesh=true`). Enabled when selection resolves to at least one object/volume. Object selection repairs every volume of every sorted unique object; multi-volume selection repairs the selected volumes (`get_selection_indexes` vol_idxs). | `Project::repair_volumes` over a caller-selected list | Core/wasm list/volume-scoped calls; UI item for multi-object and multi-volume selections |
| **Fix All** plate menu | `GUI_Factories.cpp:2050-2068` | Plate menu → Modify submenu (`Graphic` visibility: model nonempty). Enabled when selected plate nonempty. Calls `fix_all_through_cgal(false)`: object indices on the **selected plate**, sorted/unique, all volumes. | `Project::repair_volumes` | Current-plate selection from `PlaterSession.plates[current_plate]`, result summary, UI submenu |
| **Fix All Plates** plate menu | `GUI_Factories.cpp:2050-2068` | Same Modify submenu; enabled when model has objects. Calls `fix_all_through_cgal(true)`: every model object, all volumes, in model order. | `Project::repair_volumes` | Result summary, UI submenu |
| **Warning icon** object/part list | `GUI_ObjectList.cpp:614-617`; `ObjectDataViewModel.cpp:150-300,433-490`; `GUI_ObjectList.cpp:6701-6716,752-761,1675-1683` | `get_warning_icon_name`: `obj_warning` when `!stats.manifold()` (open_edges > 0) **or** `stats.repaired()` (any `RepairedMeshErrors` counter > 0); otherwise no icon. `render_stats`/object `get_object_stl_stats` sums `open_edges` and `repaired_errors` over all volumes (`Model.cpp:2638-2661`); volume row uses its own `mesh().stats()`. Clicking the icon in the Name column runs `fix_through_cgal()` on the current selection (`GUI_ObjectList.cpp:1675-1683`). Repaired-errors count sums `degenerate_facets + edges_fixed + facets_removed + facets_reversed + backwards_edges` (`Model.cpp:2663-2670,2909-2916`). | `ProjectVolume` has triangles + `MeshStatistics`; `print_info.rs` computes open edges for `--info` | Public mesh-health API; wasm scene fields (`openEdges`, `repairedErrors`, `warning`, `warningTooltip`); object list icon + click; reset stats on successful repair |
| **Warning tooltip** | `GUI_ObjectList.cpp:619-679,740-762` | Only shown when warning icon exists (no tooltip if manifold and unrepaired). If repaired: `N error repaired`/`N errors repaired` + newline. If open_edges > 0: `Remaining errors:` newline, tab + `M non-manifold edge`/`edges` + newline. Icon tooltip appends newline + `Click the icon to repair model object`. | None | Exact formatted tooltip in core/wasm; UI `title` and name-cell icon |
| **Object info line** | `Plater.cpp:23756-23855`; `GUI_ObjectList.cpp:619-679`; `GLCanvas3D.cpp:6090-6102`; `GUI_ObjectList.cpp:4060-4072` | `show_object_info` runs on selection changes/load. Single object/instance/volume: `Object name: %1%`, `Size: %1% x %2% x %3% mm`, `Volume: %1% mm³`, `Triangles: %1%`, then `<Error>` + `info_manifold` + `</Error>`. `info_manifold` = repaired count line when manifold; else `Error: %1% non-manifold edge.`/`edges.` (plus newline + repaired line if both). If open edges > 0 adds two lines: `Tips:` and `Use "Fix Model" to repair the mesh.` Multi-selection text: `Number of currently selected parts: %1%` or `Number of currently selected objects: %1%`. | None in core/wasm; `print_info.rs` has size/volume/triangles for `--info` | Core formatting query/JSON for object info; wasm call; browser info notice (slice 2) |
| **Damaged-load notification** | `NotificationManager.cpp:3436-3470`; `Plater.cpp:23756-23855,14119-14123`; `GLCanvas3D.cpp:6100`; `GUI_ObjectList.cpp:4069` | Object info notification is shown on selection after load; when `non_manifold_edges > 0` it is warning-coloured, hidden while the current panel is not the 3D view (`is_hidden = current_panel != view3D`), and carries clickable hyper-text `" (Repair)"`. Clicking queues `EVT_REPAIR_MODEL` → `Plater::priv::on_repair_model` → `obj_list()->fix_through_cgal()` on the current selection. Closed meshes with only repaired-errors history are informational, no `(Repair)` link. | None | Browser notification showing info line and `(Repair)` link (only when open edges > 0) calling the same selection repair; dismiss/replace behavior based on selection |
| **Messages after repair** | `GUI_ObjectList.cpp:6527-6589` | Blocks built in order: repaired objects (`The following model object has been repaired:`/`The following model objects have been repaired:` + `\n   - name` each); failed (`Failed to repair the following model object:`/`objects:` + `\n   - name: reason`); unchanged (`N model object needed no repair.`/`N model objects needed no repair.`). Blocks joined by blank line. Empty result (cancel) = `Repairing was canceled`. Failure still counts modified object when other volumes repaired (`if (modified)` runs before failed classification). Failure reason for multi-volume object prefixes `volume.name: `; single-volume selection does not. | None | Core outcome list + exact message formatting; wasm JSON; UI notification |
| **Painting removed notification** | `GUI_ObjectList.cpp:6509-6527,6552-6554`; `Plater.cpp:22354-22360`; `Model.cpp:2177-2216,3042-3059` | `keep_painting` from app config (`Preferences.cpp:2376-2377`, key `keep_painting`, missing key = false; stale default is false). When a repair modified the mesh: if `keep_painting`, `save_painting` before `set_mesh` then `restore_painting` spatial remap; if false, `restore_painting(null)` calls `reset_extra_facets` clearing supported/seam/mmu/fuzzy (and Ares's face properties). If any model in the repair lost painted-volume count, pushes `Custom supports and color painting were removed before repairing.` | Ares always remaps annotations (`ProjectVolume::repair_mesh`); no `keep_painting` flag | Add `keep_painting` parameter (default false in window; CLI stays true), clear annotations when false, detect painted count drop, expose notification text |
| **Mesh change** | `Model.cpp:3042-3059`; `GUI_ObjectList.cpp:6514-6527`; `Plater.cpp:22362-22372` | On success with `stats.modified`: copy repaired mesh, recalc convex hull, invalidate 2D hull, `set_new_unique_id`, restore painting, invalidate object bounding box; `ensure_on_bed()` grounds auto-drop objects (`Model.cpp:1909-1926`, `allow_negative_z=false`); `changed_mesh` re-projects SLA points/holes, updates view/list, schedules background process; `notify_instance_update(obj_idx,0)` and error-icon/info refresh. | `ProjectVolume::repair_mesh` remaps + clears hull/mesh preparation; no bed settle, no object list notify | Call `ProjectObject::ensure_on_bed` after modified repair; mark object as edited for slice/save (`split_objects`); notify instance/plates; refresh scene geometry |
| **Cut info** | `Model.cpp:3042-3059`; `GUI_ObjectList.cpp:6458-6589`; `Plater.cpp:22362-22372` | Repair does not call `invalidate_cut_info` and does not clear `cut_id`/cut connectors. All object volumes, including cut connector volumes, pass through the same repair loop; cut identity remains valid. | `cut_information` metadata on project/object | Preserve cut identity; test with a cut project |
| **Position on bed** | `Model.cpp:1909-1926`; `GUI_ObjectList.cpp:6520-6521` | After modified repair calls `ensure_on_bed()` with `allow_negative_z=false`: only when object `auto_drop` is true, shifts all instances (and import instances) so min Z of object is 0; XY unchanged. No shift on failure/unchanged. | `ensure_on_bed` exists internal to project domain | Expose object settle helper and call per modified object; test z shift on floating damaged object |
| **Undo step** | `GUI_ObjectList.cpp:6538`; `Plater::TakeSnapshot`; `UndoRedo.hpp:98` | Early return when no targets/gizmo open. Otherwise one `TakeSnapshot` with name `"Repairing model object"` before the progress dialog, covering all models in Fix Model/Fix All/Fix All Plates; one undo row even if nothing changed/failed. Single snapshot type Action. | Web undo stack exists (`takeSnapshot`/`discardSnapshot`), core snapshots include meshes | UI state method takes exactly one snapshot named `Repairing model object`; browser spec checks one undo row restores damaged mesh/stats/paint |
| **`mesh_stat` in saved 3MF** | `Model.cpp:3042-3055`; `MeshRepair.cpp:1185-1213`; `bbs_3mf.cpp:8425-8432` | `TriangleMesh(indexed_triangle_set&&, RepairedMeshErrors())` is constructed with default empty `repaired_errors`, so a modified repair resets `edges_fixed`, `degenerate_facets`, `facets_removed`, `facets_reversed`, `backwards_edges` to zero in saved `<mesh_stat>`. Unchanged/failed repair leaves the input mesh and its existing `mesh_stat` untouched (including nonzero saved counters from a damaged import). | Export writes `mesh_stat` from `MeshGeometry.repair_statistics`; current `with_triangles` copies old stats (wrong after modified repair) | Reset repair statistics to default only when modified; probe/test saved 3MF `mesh_stat` for modified/unmodified/failed |

## Ares boundary and slices

**Core destination**: new `PlaterSession` methods in
`crates/ares-core/src/plater/session/fix_model.rs` (selection-scoped repair,
one `FixModelReport` per action) over shared `project/domain/repair.rs`
working on `ModelVolume`; `Project::repair_volumes` keeps CLI behavior
(`keep_painting=true`, warn-and-continue). Each volume repair returns
`Unchanged` / `Repaired` / `Failed(reason)`; `NoVolume` failure maps to
`The mesh does not enclose any volume.` and stays a failure for the window
while CLI keeps its existing swallow-and-continue behavior.
`MeshStatistics` is zeroed on successful modification; `ensure_on_bed` and
session edit bookkeeping (`split_objects`, plate notifications) run per
modified object. Core also formats the native repair message blocks and
exposes mesh health (`open_edges`, repaired error count, warning, exact
tooltip/info strings) so TypeScript contains no repair logic.

**Wasm calls**: `fixModel(objects, keepPainting)`,
`fixModelVolumes(object, volumes, keepPainting)`, and
`fixAll(allPlates, keepPainting)` return the JSON report (repaired names,
failed name/reason pairs, unchanged count, paintingRemoved, message,
paintingNotice, modified object indices); `loadScene`/`layout` volume and
object metadata carries mesh health fields. The TypeScript worker adds
`platerFixModel` and `PlaterSession` wrapper methods returning
`{ outcome, layout }`; mesh-changing results refresh the full scene.

**Slice 1 tests**: damaged-mesh matrix (open edges, flipped faces, duplicated
faces, degenerate faces, non-manifold edges, several shells) built from the
tracked 3MF fixture; original CLI `--repair` exports the expected repaired
3MF/mesh and `mesh_stat`, and the wasm session `fixModel(..., true)` result
must match it; a window-rule probe cut from `FixModelByCgal.cpp` /
`GUI_ObjectList.cpp` covers `keep_painting=false`, messages, bed shift, cut
info, undo name, warning/tooltip/info strings and saved `mesh_stat` for
unchanged/failed/modified cases.

**Slice 2 UI**: `ObjectMenu.tsx` uses the flat browser context menu and adds
`FixModelMenuItem` for an object/instance, a part row and multi-object or
multi-volume selections (`FixModelMenu.tsx`); `PlateMenu.tsx` adds Fix All
(current plate, selecting it first like Delete All) and Fix All Plates with
the native enabled rules. `ObjectList.tsx` shows `.object-warning` on object
and part rows when the wasm scene health has `warning`, with the exact
`warningTooltip` (click repairs that row). `ObjectInfoNotice.tsx` queries
`objectInfo` and shows the info line plus the clickable ` (Repair)` link when
open edges remain; after load with no explicit selection it picks the first
warning object (native selects loaded geometry). `state/fixModel.ts` takes exactly one undo snapshot named `Repairing model
object` before all three operations, keeps it for unchanged/failed outcomes as
native does, refreshes the scene for changed meshes, and maps the wasm result to
the two host notices: `cgalFinishedNotice` (CgalFinished, PrintInfoShort, 5 s)
and `paintingRemovedNotice` (CustomSupportsAndSeamRemovedAfterRepair, PrintInfo,
10 s). `web-notifications.md` section 8 lists their texts, test ids and close
behavior. The browser has no preference row for `keep_painting` yet, so
menu calls pass the default false; the wasm API accepts the preference value
for a later settings row. `web/e2e/fixModel.spec.ts` covers the damaged-model
warning/tooltip, info notice, `(Repair)` click, result message, one undo row,
object menu Fix Model, plate menu Fix All/Fix All Plates and multi-selection
Fix Model; fixtures are saved by 2.5.5 under `tests/parity/fix-model/`.

## Object info line and selection corrections

`Plater::show_object_info` (`Plater.cpp:23757-23852`) formats every number with
C++ ostream default precision (6 significant digits, `%g`); the shared
`crates/ares-core/src/ostream.rs::ostream` moved from `motion/format.rs` is
used for size and volume. Object `Triangles` (`facets_count`,
`Model.cpp:2088`) and `Size` (`instance_convex_hull_bounding_box`,
`Model.cpp:1816`) count **model parts only**; the object volume comes from
`get_object_stl_stats` (`Model.cpp:2638`), summing in float with
`instances[0]`. A selected part uses its own volume mesh stats and hull size
with the selected instance. `<Error>`/`</Error>` are colour markers stripped by
`NotificationManager::PopNotification::count_lines` (`NotificationManager.cpp:530-550`)
before display, so the returned text has no markers. A whole object with
several instances shows no line; more than one selected part/object shows
`Number of currently selected parts: N` / `Number of currently selected objects: N`.
Nothing selected shows no line; the load-time line is only for the load itself
and Escape or a selection change clears it. The probe's `info` mode compiles
the source-cut `show_object_info` body (`show_object_info_span.inc`) and
compares its displayed text for the non-round volume, part+modifier,
scaled/rotated instance, second instance, selected part, multi-selection and
open-mesh cases. Mesh health caches the open-edge count in `MeshGeometry`
(`OnceLock`). A repair with `modifiedObjects` empty leaves plate viewers and
the sliced state untouched.

## Selection type, mode and count

`Plater::show_object_info` (`Plater.cpp:23757-23852`) does not decide which line
a selection gets from the item kind it came from. In 2.5.5 the object-list
selection is first expanded into GLVolumes by
`ObjectList::update_selections_on_canvas` (`GUI_ObjectList.cpp:5287-5401`):
a volume row selects that volume at the current instance, an instance row
selects all volumes of the instance, and an object row selects all volumes of
all its instances. Volume rows leave the selection mode at `Volume`; an
object or instance row sets `Instance`. `Selection::update_type`
(`Selection.cpp:2317-2543`) then fills the content map, derives the selection
type from the selected volumes' object/volume/instance counts, and overrides
the mode to `Instance` for whole-object and whole-instance selections.
`show_object_info` only reads that state: a multi-volume selection that is not
`SingleFullObject` shows the `parts` or `objects` count using the mode (with
the `objects` count equal to the distinct selected objects), modifiers and
other non-model parts are `SingleModifier` and show no line, a whole
multi-instance object shows no line, and a single model-part volume or whole
single-instance object shows the part or object line.

The core API therefore takes the list of selected object-list items
(`object`, optional `instance`, optional `volume`) and derives mode, type and
counts in `ares-core`, matching `update_selections_on_canvas` and
`update_type`. The browser notice component only maps its scene ids to object /
instance / volume indices and passes the list; it keeps no selection rules.
The source-cut probe builds a GLVolume list from the selector's volume items
and runs the cut `Selection::update_type` span before the cut
`show_object_info` span, so the parity cases compare the text the original
derives for non-model parts, partial and complete instance selections, all
parts, mixed object/part selections and a real model part.
