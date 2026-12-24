# Plater: Align and Distribute in Object coordinates

Port of `GLGizmoAlignment` alignment and distribution in the object frame
(OrcaSlicer 2.5.0, `40ecc66f7`). Upstream paths are relative to `src/slic3r/GUI/`.
The context menu stays on world axes; the Move gizmo panel's Align/Distribute
uses the selected World/Object choice.

## Upstream boundary

| Upstream | Behaviour |
| --- | --- |
| `GLGizmoAlignment.cpp:581-592` | `reference_basis(align_parent)` is world (`Identity`) when object coordinates are off, the selection is empty, or `align_parent && !is_parts_selection(true)` (plate alignment of whole objects). Otherwise it is the first selected volume's instance rotation with scaling removed (`Geometry.cpp:624-628`, `reset_scaling_factor`: `U · Vᵀ · mirror`). For parts aligned to the parent object in Volume mode, `is_parts_selection(true)` is true, so the parent object alignment uses the object axes when Object is chosen. |
| `GLGizmoAlignment.cpp:24-49, 588-592` | `world_to_frame(basis)` is `basisᵀ`; boxes are `volume_box_in_frame` / `instance_box_in_frame` (mesh vertices transformed by `basisᵀ · instance · volume`) and the shift is converted back with `basis · displacement` (`align_objects_generic` `:438`, `align_to_center` `:159,178,201,223`, distribute `:491,525`). |
| `GLGizmoAlignment.cpp:33-44, 594-619` | Whole-object alignment and distribution iterate the selected `(object, instance)` entries from `Selection::get_content()`, so copies of one object are independent selected instances; `instance_box_in_frame` uses the model-part mesh box. |
| `GLGizmoAlignment.cpp:276-444` | Extrema and centers align against the selection or parent box in the frame; only shifts greater than `1e-6` move (`:437-439`), centers move unconditionally (`:221-223`). `apply_transformation` translates one instance (`Selection::translate(obj, inst, displacement)`, `Selection.cpp:1758-1772`). |
| `GLGizmoAlignment.cpp:447-531` | Distribution sorts selected instances by frame box center, fixes the two endpoints, and moves only interior entries to equally spaced targets when their offset exceeds `1e-6`; three or more selected entries are required (`can_distribute`, `:538-542`). |
| `GLGizmoAlignment.cpp:533-542, 719-764` | Whole-instance Z aligns/distributes refuse when any selected object has Auto-Drop on. Parts selections skip the Auto-Drop, Z-parent and same-plate gates (`:727-736`), so parts may align to their parent object in Z. |
| `GLGizmoAlignment.cpp:709-717`, `GLCanvas3D.cpp:5763-5774` | `finish_operation` ends in `do_move`, whose drop pass lowers an Auto-Drop instance whose bottom is above `SINKING_Z_THRESHOLD` (`Model.hpp:1781`, `-0.001`). With a tilted object an X/Y alignment changes Z and the moved Auto-Drop copies are dropped after the alignment. |
| `GizmoObjectManipulation.cpp:926-1010` | The Move panel's alignment controls use the panel's World/Object choice (`set_object_cs(is_instance_coordinates())`); parts aligned to the parent object are enabled in Z (`is_parts_selection(true)`). |

## Derivation of expected values

Fixtures from the chain plan: **parts** is `parts_input()` in
`orca_parity/plater_align_parts.rs` (part offsets `(-25,-20,-4)`,
`(-10,0,4)`, `(25,20,0)`, equal boxes); **copies** is
`tests/parity/plater-scale/two-instances.3mf` (10 mm cube copies at
`(90,110,5)` and `(130,110,5)`).

| Case | Derivation | Expected |
| --- | --- | --- |
| N4: parts, object turned 30° Z, X center of parts 0 and 1 | In the object frame the part X centers are `-25` and `-10`; their mean is `-17.5`. Frame shifts `+7.5` and `-7.5` become local offsets `(-17.5,-20,-4)` and `(-17.5,0,4)`. World axes would instead align rotated world X centers `-11.650635` and `-8.660254`, giving shifts converted back to local offsets of `(+1.294873,-0.747595)` and `(-1.294873,+0.747595)`. | part offsets `(-17.5,-20,-4)` and `(-17.5,0,4)` |
| N5: parts 1 and 2 to the parent's bottom in Z | Parent box Z min is `-4`; selected parts Z min is `0`; shared shift `-4`. Parts skip the Z-parent gate. | parts 1 and 2 Z offsets `0` and `-4` |
| N6: copies, both turned 30° about Z, X min | In frame `Rz30`, copy center projection on frame X is `90·cos30 + 110·sin30 = 132.9422863` and `130·cos30 + 110·sin30 = 167.5833025`; box half width 5; X min aligns the second to the first with frame shift `-34.6410162`; world displacement `Rz30·(-34.6410162,0,0) = (-30,-17.3205081,0)`. | second copy offset `(100, 92.6794919, 5)` |
| N7: three copies turned 30° at X 90,100,130, Y 110, distribute X | Frame X centers `x·c + 110·s`: `132.9422863`, `141.6025404`, `167.5833025`; interval `(167.5833025-132.9422863)/2 = 17.3205081`; middle target `150.2627944`, frame shift `+8.6602540`; world shift `Rz30·(8.6602540,0,0) = (7.5,4.3301270,0)`. | middle copy offset `(107.5, 114.3301270, 5)` |
| Tilted alignment drop | Two copies tilted 30° about X at offsets z `5(cos30+sin30)=6.8301270`; the second is moved +20 in Y. In frame `Rx30` their frame Y centers differ by `20·cos30 = 17.3205081`. Y max moves the first copy by `Rx30·(0,17.3205081,0) = (0,15,8.6602540)`, to `(90,125,15.4903810)`; its bottom is then `8.6602540 > -0.001`, so the Auto-Drop drop lowers it by `8.6602540` back to offset `(90,125,6.8301270)` with bottom 0. | first copy `(90,125,6.8301270)`, second `(130,130,6.8301270)` |
| Lowest-index frame: copy 0 turned 30° Z, copy 1 identity, pairs passed `[(0,1),(0,0)]`, X min | Sorted frame is copy 0: axis X `(cos30,sin30)`. Copy 0 frame X min `90c+110s-5 = 127.9422863`; copy 1 box half extent along frame X `5(c+s) = 6.8301270`, center `130c+110s = 167.5833025`, min `160.7531755`; frame shift `-32.8108891`; world shift `Rz30·shift = (-28.4150635,-16.4054446,0)`. | copy 1 offset `(101.5849365, 93.5945554, 5)`; click order would use copy 1 identity and give `(88.170,110,5)` |
| Scaled and mirrored first copy: Mirror X, Size X 15 mm on both copies; X min Object | Basis `reset_scaling_factor(diag(-1.5,1,1)) = diag(-1,1,1)`, frame X `(-1,0,0)`. Copy 1 is moved +20 in Y first (`(130,130,5)`). Frame boxes copy 0 `[-97.5,-82.5]`, copy 1 `[-137.5,-122.5]` on X; X min reference `-137.5` moves copy 0 frame `-40`, world `+40`. | copy 0 `(130,110,5)`, copy 1 `(130,130,5)`, linear `diag(-1.5,1,1)`; world axes would move copy 1 to `(90,130,5)` |

## Ares destination

- `crates/ares-core/src/plater/align/frame.rs` (new): reference basis
  (`without_scaling_factor` of the first selected instance for Object, Identity
  for World or whole-object plate align), framed instance/volume boxes (vertices
  multiplied by `basisᵀ`), the drop-all
  pass matching `GLCanvas3D::do_move`.
- `crates/ares-core/src/plater/align/coordinates.rs` (new): `align_instances`
  and `distribute_instances` take explicit selected `(object, instance)` pairs
  and a `CoordinateType`; `align(objects, ...)` and `distribute(objects, ...)`
  expand objects to all their instances and call the instance entry points on
  World axes. The selected pairs are sorted and deduplicated so the first is
  the lowest `(object, instance)` index, as `get_first_volume()` uses the lowest
  volume index; an empty selection returns the refusal before indexing. The
  reference and union coordinates are computed once, with plate mode replacing
  only the reference. `align_parts` / `distribute_parts` take their coordinate
  frame in `PartsAlign.coordinates` / `PartsDistribute.coordinates`; parts skip
  the gates and get the same finish drop. `PartsAlign.coordinates` and the
  required parts `coordinates` JSON field keep signatures within clippy limits
  with no allows.
- WASM/JS: `alignInstances` / `distributeInstances` take explicit pairs and
  coordinates; object-list `align` / `distribute` stay World and take no
  coordinates; parts JSON requires `coordinates`. The TS client and `partsOps`
  require coordinates for parts, and the context menu passes `"world"`.
- Web: `ObjectManipulationAlign.tsx` uses the selector's coordinate type and
  implements `is_parts_selection`: one selected instance in Instance mode
  aligns/distributes its model parts within Selection (count = model parts, no
  Auto-Drop gate, cut object counts 0) while Plate aligns the whole instance
  (including a cut object); a Volume selection aligns parts to the parent Object
  at any Z. When parts of two objects or copies are selected and
  `partsSelection` is null, all buttons are disabled rather than falling back to
  the panel object's copies. Plate buttons are disabled unless all selected
  copies share one plate. The reference resets whenever can-align-within
  changes. Distribute X/Y/Z buttons are in the Move panel; context-menu
  align/distribute stays World and passes `"world"` for parts. While a part is
  selected the selector stays enabled for Align while fields stay disabled.

## Included and deferred

- Included: World and Object axes in whole-instance align/distribute,
  parts align/distribute in Instance and Volume modes, copies as an explicit
  selection, lowest-index frame, empty-selection refusal, parent Z align for
  parts, post-alignment drop with Auto Drop, panel coordinate plumbing,
  distribute row and plate/reference button states.
- Performance: an Object Scale drag on 1,000,000 non-indexed triangles
  (3,000,000 display vertices) measured 161.9 ms/step median with vertex
  projection (above the 8 ms limit); the orthogonal-column closed form applies the affine change
  `M = group.matrix * baseMatrix^-1` to the cached centre and scales the size
  by `|f|`; it measured 0.01265 ms median (0.5337 ms max) for scale and 0.00583 ms
  median (1.8771 ms max) for a body move over 50 steps, matching vertex
  projection on a rotated, mirrored, non-uniformly scaled off-centre case to
  1.08e-13 and on a translated case to 1.46e-14. Skewed linear
  parts keep the vertex projection.
- Deferred: part panel fields (chain 4), rotate in object axes, alignment
  previews/hover boxes, menu icons.

## Verification

- `crates/ares-cli/tests/orca_parity/plater_object_align.rs`: N4-N7, copies
  selection, mirrored/scaled instances, drop after tilted alignment, parts
  parent Z, world regression, WASM/core saved-project equality; Native slices
  for saved projects where a comparison is meaningful.
- `web/e2e/plateObjectAlign.spec.ts`: panel align/distribute in Object axes,
  Instance-mode parts within Selection and Plate whole-object align, parts Z to
  parent, distribute row, invalid mixed-parts disablement, cross-plate Plate
  disablement, reference reset, and Native slice equality.
