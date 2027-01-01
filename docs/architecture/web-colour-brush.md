# Web plater: Color Painting brush (Triangle, Fill, Shift erase, Erase all)

## Problem

Color Painting in the web plater lists and remaps the painted filaments of an opened project, but nothing paints. The
object keeps its base filament colour in the viewport, so painting it is blind. In OrcaSlicer the gizmo's Filaments
row picks a filament, the Tool type row picks a brush, a left click paints the triangles under the cursor with the
picked filament, Shift with a left click erases, and "Erase all" clears the object's painting. The object is drawn
in its painted colours.

## Upstream boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).

`src/slic3r/GUI/Gizmos/GLGizmoMmuSegmentation.cpp`, `.hpp`:

- **Filaments row** (`:440-466`): one button per filament, up to `EnforcerBlockerType::ExtruderMax`. A click sets
  `m_selected_extruder_idx`, 0 on open (`:113`). A left click paints state `m_selected_extruder_idx + 1`
  (`get_left_button_state_type`, `.hpp:104`). The right button paints nothing (`.hpp:105`).
- **Tool type row** (`:507-553`): Circle, Sphere, Triangle, Height Range, Fill, Gap Fill. The gizmo opens on Circle
  (`:186`). A tool change clears the seed-fill selection (`:537-542`).
  - **Triangle** (`:582-596`): `ToolType::BRUSH` with `CursorType::POINTER`.
  - **Fill** (`:597-622`): `ToolType::BUCKET_FILL`. Edge detection is on (`m_detect_geometry_edge`, `.hpp:126`) with
    `m_smart_fill_angle` 30 (`GLGizmoPainterBase.hpp:299`); off sends -1 (`:618`).
- **Erase all** (`:666-683`): disabled while `ModelObject::is_mm_painted()` is false (no model part has painting).
  It takes the snapshot "Reset selection" (`GizmoAction`), calls `TriangleSelector::reset()` on every model part and
  then `update_model_object`.
- **`update_model_object`** (`:699-721`): each model part's `mmu_segmentation_facets.set(selector)`. If any part
  changed, the used filaments are refreshed (`update_used_filaments`).
- **Snapshot names** (`handle_snapshot_action_name`, `:834-843`): Shift gives "Remove painted color"; otherwise
  "Painted using: Filament %1%" with the 0-based `m_selected_extruder_idx`.

`src/slic3r/GUI/Gizmos/GLGizmoPainterBase.cpp`, `gizmo_event`:

- **Hover** (`:955-1023`): for Fill and the Triangle pointer, a move over a mesh runs
  `bucket_fill_select_triangles(mesh_hit, facet_idx, clp, angle, propagate, true)` on that part's selector. The
  Triangle pointer passes angle -1 and no propagation; Fill passes the smart fill angle with propagation.
  `mesh_hit` is in the part's mesh coordinates and `facet_idx` indexes the part's mesh triangles.
- **Left down** (`:905-925`): Shift sets the new state to `NONE`. The part under the cursor gets
  `seed_fill_apply_on_triangles(new_state)`, then the same select runs again at the press.
- **Left up** (`:1026-1036`): one snapshot named as above, then `update_model_object`.

`src/libslic3r/TriangleSelector.cpp`:

- `select_unsplit_triangle` (`:257-298`): the leaf under the hit, by `is_point_inside_triangle` (barycentric
  coordinates in [0, 1], `:251`) through the children of the picked mesh triangle.
- `bucket_fill_select_triangles` (`:547-618`): clears the seed-fill selection
  (`seed_fill_unselect_all_triangles`, `:2055`). Without propagation it selects the start leaf only. Otherwise a
  breadth-first walk from the start leaf over the leaves touching each leaf's edges (`append_touching_subtriangles`,
  `:487-508`, with `triangle_subtriangles` `:701-727`) and its propagated neighbours (`precompute_all_neighbors`,
  `:442-485`, `child_neighbors_propagated` `:898-963`). A leaf joins when it has the start leaf's state and, with
  an angle, the clamped dot product of the two source triangles' normals is at least `cos(angle) - EPSILON`.
- `seed_fill_apply_on_triangles` (`:2076-2087`): the selected leaves take the new state. Then each split triangle
  goes through `remove_useless_children` (`:1236-1270`), which collapses children that are all leaves of one
  state into their parent (`undivide_triangle`, `:1198`).
- `reset` (`:1350-1367`): every triangle back to an unsplit, unpainted mesh triangle.
- `serialize` (`:1717-1800`): the split and state nibbles of each split or painted mesh triangle, children in
  reverse order.
- `get_facets(std::vector<indexed_triangle_set>&)` (`:1514-1538`): the leaves of each state, for rendering.

`src/libslic3r/Model.cpp`, `.hpp`: `FacetsAnnotation::set` (`:4091-4100`) stores a serialization that differs and
touches the timestamp; `reset` (`:4102-4107`) clears and touches it; `equals` (`:4167-4171`) compares the data
only. The timestamp is `ObjectWithTimestamp::touch` (`ObjectID.hpp:135`).

`src/slic3r/GUI/3DScene.cpp`, `GLVolume::simple_render` (`:708-790`): a painted part is drawn as one model per state
from `FacetsAnnotation::get_facets` (`Model.cpp:4043-4047`), rebuilt when the annotation's timestamp changes. State
0 takes the part's `extruder_id()` colour (clamped to the filament list); state `n` takes filament `n`'s colour,
or filament 1's when there is no filament `n`.

## Destination

- **Core**, `crates/ares-core/src/project/facets_annotation/`:
  - The existing `Selector` (deserialize, strict and ordinary facets) gains the painting side in a new
    `selector/paint.rs`: `select_unsplit_triangle`, `bucket_fill_select_triangles` with the touching and
    propagated neighbours, `seed_fill_apply_on_triangles` with `remove_useless_children`, and `serialize` back into
    a `FacetsAnnotation`. An undivided triangle's children become unreachable; nothing reads them again.
  - `FacetsAnnotation` gains its timestamp: `set` touches it when the data changes, a loaded painting is touched,
    and equality stays `equals` (the data only).
  - `PlaterSession::paint_facets(object, volume, channel, (triangle, hit), (tool, state))` ports one left press for the
    Triangle and Fill tools: select at the hit, apply the state, `set`. `PlaterSession::erase_paint(object, channel)` ports
    Erase all: every model part's selector is reset and `update_model_object` (`:699-721`) `set`s each part's
    painting, so only the parts that had painting change. Both store each changed part's painting in `paint_edits`, keyed
    by channel, which every reload replays and every snapshot keeps, as Remap does.
  - `ProjectVolume::is_painted(channel)` generalizes `Model.hpp:1153-1156`; an object is painted when any of its volumes
    is (`ModelObject::is_*_painted`).
- **WASM**, `crates/ares-wasm/src/plater/`: `paintFacets`, `erasePaint` and `paintedFacets` take the paint channel and
  return the layout. Each layout and scene volume carries `paintTimestamps` for all four channels, and each object
  `painted` booleans. `paintedFacets(object, volume, channel)` returns a part's leaves grouped by state: the
  timestamp, the triangle count of each state 0 to the channel maximum (Color 0..=32), and the positions in mesh
  coordinates.
- **Package**, `web/packages/ares-wasm-js`: the two edits and the `paintedFacets` request.
- **Web**:
  - `ColorPaintingPanel.tsx`: the Filaments row (one button per filament, filament 1 picked on open), the Tool type
    row with Triangle and Fill enabled and Circle, Sphere, Height Range and Gap Fill shown disabled, and Erase all,
    disabled while the object is not painted. Erase all takes the snapshot "Reset selection".
  - The viewport, while Color Painting is open: a left press on a model part of the selected object paints, under
    one snapshot named as upstream, and neither orbits, drags nor picks. The press sends the part's triangle index
    under the cursor (the hit face of the part's own index buffer) and the hit point in the part's mesh
    coordinates. Shift sends state 0.
  - The viewport draws a painted part from its `paintedFacets`, one group per state with the colour rule of
    `simple_render`, and fetches them again when the volume's timestamp differs from the drawn one. Picking keeps
    the part's own mesh.
  - `data-gizmo` publishes, in this mode, the screen positions of the selected instance's bounding box corners, so
    tests can press on a known triangle.

## Included

- The Filaments row, Triangle and Fill (edge detection on, 30°), Shift erase, and Erase all.
- One snapshot per press and per Erase all; undo and redo restore the painting.
- The painting in the used-filaments row, the saved project, the slice, and the viewport colours.

## Deferred

- Circle, Sphere, Height Range and Gap Fill (`select_patch` and its triangle splitting): their buttons are disabled,
  and the panel opens on Triangle instead of upstream's Circle.
- Editing edge detection and the smart fill angle, and the mouse wheel on them.
- Hover highlighting of the seed-fill selection before the press.
- Drag strokes: a drag paints at the press only.
- The vertical and horizontal filters, the clipping plane, and painting on overhangs only.
- The number keys, the N key and the "Shortcut Key" tooltips.
- Paint on other volume types: upstream paints model parts only, and so does this slice.

## Verification

**Native GUI setup.** The wizard's webview aborts in the measurement environment, so the GUI data directory is set
up as the wizard's apply path writes it, with no step of its own:

- Path: the printer combo's "Select/Remove printers" item (`PresetComboBoxes.cpp:1542`) runs `GUI_App::run_wizard`
  (`GUI_App.cpp:9964`), which shows `GuideFrame` (`WebGuideDialog.cpp`). The page sends every checked model
  (`resources/web/guide/21/common.js:388-411`); `save_userguide_models` (`WebGuideDialog.cpp:607-660`) and
  `SaveProfileData` (`:1690-1748`) keep them, `SaveProfile` (`:910-968`) and `apply_config` (`:1005-1213`) write
  them.
- `data/system`: a vendor that is not installed gets its bundled `<vendor>.opc` copied into `data/system`
  (`install_vendor_bundles_from_resources`, `utils.cpp:2086-2185`), and `PresetBundle::apply_vendor_config`
  (`PresetBundle.cpp:1952-2075`) loads it.
- `OrcaSlicer.conf`: the `models` list keeps the models already checked plus the new one, each with all its nozzle
  variants (`nozzle_diameter` of the model JSON, `PresetBundle.cpp:8319-8331`) joined by `;`, sorted by vendor and
  model (`AppConfig.cpp:1145-1165`). The `filaments` list is the existing one plus the model's
  `default_materials` (`PresetBundle.cpp:8368-8376`, `BuildProfileJson` `WebGuideDialog.cpp:1385-1460`) that are
  listed system filaments.
- The rest of the apply (`load_presets`, `export_selections`) runs in the GUI itself at its next start.

A script does exactly this for the Creality Ender-3 on top of the shipped Bambu models, and refuses a stale vendor
directory or a default material whose listing is undecided. With it, Native GUI selects the system presets the
painted-beam project names, and the Native command line slices the GUI's saves unmodified.

**Native GUI witness.** OrcaSlicer 2.5.0 with the Creality models installed, `painted-split-beam-on.3mf` opened,
the object selected and Color Painting opened (N). The object's base part is a 20 × 20 × 10 box whose top face is
mesh triangles 2 and 3; triangles 8-11 are painted (`4`, `4`, `481`, `8`). Each step starts from the fixture:

| Step                                   | Save (base part)                                                                           |
| -------------------------------------- | ------------------------------------------------------------------------------------------ |
| Filament 2, Fill, click the top face   | triangles 2 and 3 are `8`; 8-11 unchanged; overlay part unchanged                          |
| Ctrl+Z after the Fill                  | the fixture's painting, in one step                                                        |
| Filament 2, Triangle, click triangle 3 | triangle 3 is `8`; the rest unchanged                                                      |
| Shift with a click on that triangle    | the fixture's painting                                                                     |
| Erase all                              | no `paint_color` on either part; Erase all disabled; the object list shows filament 1 only |

**Both Native lanes.** The four GUI saves, sliced unmodified by the official and the seeded Native command line:

| Save        | Exit | Tool changes | Last layer                                                  |
| ----------- | ---- | ------------ | ----------------------------------------------------------- |
| Fill        | 0    | T0 25, T1 25 | all T1                                                      |
| Triangle    | 0    | T0 25, T1 25 | T0 surfaces, the prime tower, then T1 walls and top surface |
| Shift erase | 0    | T0 25, T1 24 | T0                                                          |
| Erase all   | 0    | T0 only      | T0                                                          |

Failing first, `web/e2e/colourBrush.spec.ts` on that fixture, in both lanes:

1. **Fill.** Filament 2 and Fill on the top face: the save's triangles 2 and 3 are `paint_color="8"` and every other
   triangle equals the fixture; the used filaments stay 1 and 2; the top face's pixels change colour; the browser
   slice equals the Native slice of the browser save. One undo saves the fixture's triangles again.
2. **Triangle.** Filament 2 and Triangle on triangle 3: only that triangle is added to the fixture, and its pixels differ from
   triangle 2's. The browser slice equals the Native slice of the save.
3. **Shift erase.** Shift with a click on the same triangle: the save's triangles equal the fixture.
4. **Erase all.** No `paint_color` in the save, the used filaments are 1, Erase all is disabled, and the browser
   slice equals the Native slice of the save, which has no T1.

The expected codes are the GUI's, and the tests assert them on the browser's save; no Native output is committed.
The Native slices use the saved-project runner of the Remap slice.

## Failure modes

1. **Fill stops at the diagonal.** Only one of the two top triangles is painted (case 1).
2. **Fill crosses the 90° edge.** The side faces are painted too (case 1).
3. **Fill crosses into other paint.** The walk ignores the start state; triangles 8-11 change (case 1).
4. **Triangle propagates** (case 2).
5. **Shift writes state 0 under a split parent instead of collapsing it**, or a collapsed parent is not written back
   unpainted: the save differs from the fixture (case 3).
6. **Serialization order.** Children written in forward order change `481` (cases 1-3).
7. **The pick is off by the volume's offset** or uses world coordinates: the wrong triangle is painted (case 2).
8. **Erase all clears only one part** (case 4).
9. **A paint edit is lost on reload.** The save or slice reloads the source project without the painting (all).
10. **Undo takes more than one step**, or a press takes none (case 1).
11. **The viewport keeps stale colours** when the timestamp is not compared (cases 1-2).

## Corrections: Color window tools and cursor

Color Painting opens on Circle (`GLGizmoMmuSegmentation.cpp:186`) and enables all six tools: Circle,
Sphere, Triangle, Height Range, Fill and Gap Fill. Circle/Sphere use the brush engine with radius
0.1..8.0 and show the brush cursor in the selected filament's colour; Vertical and Horizontal
constrain Circle/Sphere/Triangle drags and are mutually exclusive. Fill's Edge detection checkbox
(default on) controls the Smart fill angle slider (0..90°, default 30°); off sends -1, disabling the
angle limit (`:598-621`). Height Range has a 0.1..8.0 slab slider (default 0.2) and selects the
world-Z slab starting at the hit across every model part (`get_projected_height_range`,
`GLGizmoPainterBase.cpp:666-730`). Its cursor collects every facet of a part touching the slab and
walks from each, and `select_patch` gives it edge limit 0.1 (`TriangleSelector.cpp:308-375`); the
double `EPSILON` bounds and double-quotient `radius_sqr` match `TriangleSelector.cpp:1167-1197`.
Press errors propagate through the viewport handler; release also propagates a commit error while
keeping the snapshot so the failed stroke can be undone.

## Toggle Wireframe help row

`GLGizmoMmuSegmentation.cpp:160` lists `Alt+Shift+Enter` as the Toggle Wireframe shortcut, but
`Shortcuts.cpp:158` binds `ShowWireframe` to `Ctrl+Shift+Enter` and that is the key the browser
handles. The Color Painting help row takes its key label from `shortcutRegistry.display("ShowWireframe")`
so it shows the key that works; the help row keeps the original meaning "Toggle Wireframe".
