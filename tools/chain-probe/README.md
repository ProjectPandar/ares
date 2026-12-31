# chain-probe — upstream `ShortestPath.cpp` oracle for chain order parity

Standalone C++ probes that run OrcaSlicer 2.4.2's exact `chain_polylines`
(greedy2 + two-exchange) and `chain_segments_greedy_constrained_reversals`
(v1, emission reorder) on dump files produced by ares diagnostics.

The `.inc` files are verbatim extractions from
`OrcaSlicer/src/libslic3r/ShortestPath.cpp` (see the line anchors in each
file's origin commit); `KDTreeIndirect.hpp` / `MutablePriorityQueue.hpp`
are upstream headers with two local patches: a `next_highest_power_of_2`
stub for `Utils.hpp`, and a 4x node-array pad because the upstream
heap-indexed build writes past its `next_highest_power_of_2(n+1)`
allocation for deep right-most paths (upstream is saved by heap layout
luck; the pad changes nothing for valid nodes).

Build:
    g++ -O1 -DNDEBUG -std=c++17 -I. probe.cpp  -o probe
    g++ -O1 -DNDEBUG -std=c++17 -I. probe2.cpp -o probe2

probe: `./probe <ARES_DUMP_PLANECLIP dump>` — runs upstream
`chain_polylines` on the clipped plane-path fragments (the `R` raw-scaled
tails emitted by `ARES_DUMP_PLANECLIP` in `fill/plane_path.rs`) and prints
`idx=`/`R` per position for comparison against ares's own chain order.

probe2: `./probe2 <ARES_DUMP_CHAIN dump> [block]` — runs upstream
`chain_segments_greedy_constrained_reversals` on one `C/E/O` block and
marks positions that differ from ares's recorded `O` order with `DIFF`.

Findings so far (2026-09-14, octagramspiral top-surface case):
- ares's greedy2+two-exchange chain output is identical to upstream's on
  the same fragment list (order and flips).
- ares's v1 emission reorder is identical to upstream's on the same
  entity list + seed (0 DIFFs over 73 entities).
- the remaining octagramspiral divergence is therefore in the fragment
  list entering those stages — the `classic_clip` scanbeam emulation's
  output order/orientation versus orca's `intersection_pl` output.

probe4: `g++ -O1 -std=c++17 -I. -I<nix eigen>/include/eigen3 probe4.cpp -o probe4`
(needs `nix-shell -p gcc -p eigen`) — runs the vendored Clipper 6.2.6
open-path intersection (`ctIntersection`, pftNonZero, PolyTreeToPolylines)
on an `ARES_DUMP_PLANESUBJECT` subject + `ARES_DUMP_PLANEBOUND` clip
region and prints the fragment list for tie-order comparison against
ares's classic_clip output. `clipper.cpp`/`clipper.hpp` at the top level
and the `boost/`, `oneapi/`, `libslic3r/` stub dirs exist only to satisfy
the vendored header's include chain; `clipper/` holds the pristine
vendor sources.

## probe9-chain.cpp — vendored upstream chain_points (same-input oracle)

Assembles upstream's `chain_points` verbatim (ShortestPath.cpp:44-1012
template chain + MutablePriorityQueue.hpp + KDTreeIndirect.hpp) with a
mini Vec2d shim; reads `x y` pairs on stdin, prints the chained order.
Decisive use (ksr gcode layer 3, #170): ares' six surface bbox centers
from ARES_DUMP_PRELUDE feed in unchanged, and the upstream binary
prints `0 1 2 3 4 5` — identical to ares' own chain. The chain
machinery is therefore empirically exonerated: the island-order group
swap can only come from the chain INPUTS (the surface set/centers),
i.e. a slicing or surface-classification divergence on this .drc mesh.

Build: see the file header (g++ -O2 -std=c++17 -DNDEBUG with the stub
Utils.hpp providing next_highest_power_of_2).

## procgcode.patch — standalone GCodeProcessor oracle (--process-gcode)

Patches the CLI main with a `--process-gcode <file>` mode: applies a
default PrintConfig (marlin legacy, 1.75 PLA, 0.4 nozzle) before
process_file — without it the processor's per-extruder arrays are
empty and E-extrusion lines SEGFAULT (deterministic 5/5 on minimal
files; the full ksr reference never crashed because its comment
self-detection populates enough state). Build: same nix pattern as the
other patches (see `tools/chain-probe/procgcode.nix`). Verified outputs:
toolchange microbench 5.630681s, spiraltest2 3.015093s (the pre-config
binary gave 2.988959 — the spiral pin in processor/tests.rs needs
re-baselining), full ksr reference 6538.005371s (UNCHANGED by the
config — the same-stream ground truth stands).

## procgcode patch v2: ksr X2D machine caps

The --process-gcode config sets the ksr's real caps (extruding
20000 / retract 30000 / travel 9000) so the default-cap artifact does
not bind. Measured: full ksr reference 6538.005371; spiraltest2
2.988959; toolchange 5.621093. CORRECTIONS (supersede the earlier
-12ms/-26ms figures recorded here): the -12ms residual was a harness
newline bug (a fused G1 line in the GT file); with the correctly-
newlined file the toolchange-context spiral matches ares EXACTLY
(34.409561 both), and the "E-only retract block" difference is a
dump-scope artifact — upstream skips the cache push but counts the
time, same as ares. See the convergence spec #178-#179 for the full
correction chain.

## Diagnostic JSON and stable-marker variant

`--dump-color-change <json>` exports the processor's raw custom items,
normal custom times (seconds), color volumes (mm³), and these unconverted
`std::map<size_t, double>` statistics as `[filament_id, f64_mm3]` pairs:
`flush_per_filament`, `total_volumes_per_extruder`,
`model_volumes_per_extruder`, `support_volumes_per_extruder`, and
`wipe_tower_volumes_per_extruder`. Empty maps remain empty arrays. There is no
float narrowing, dense padding, allocation to events, or processor change.

The diagnostic reads G-code, not 3MF. Its bootstrap config above is replaced
from embedded G-code settings for recognized OrcaSlicer/Slic3r producers,
with defaults for absent settings (`GCodeProcessor.cpp:2620-2642`). Truncating
away the config footer changes that experiment. Load/unload/tool-change time
bootstrap defaults are zero; recognized embedded settings can override them.

The stable-marker diagnostic variant is retired: beta upstreamed the
pending-marker remap as `OptionsZCorrector::on_moves_inserted`
(`GCodeProcessor.hpp:1105-1116`, called at `GCodeProcessor.cpp:8132`),
so `ARES_PROCGCODE_BIN` (raw Native beta) is the complete authority for
ColorChange checks.

## Print statistics (Summary legend)

`print-statistics.nix` builds the seeded replay producer from the
`g3wj93ly…-orca-slicer-2.4.2-seed-replay-source` source tree with
`print-statistics.patch` applied. With `--outputdir <dir>` it also writes
`<dir>/plate_<n>.print_statistics.json` after `export_gcode`. The file
contains:

- the `PrintStatistics` totals set by `update_print_estimated_stats`
  (`GCode.cpp:1904-1940`), printed with `%.17g`;
- `modes[Normal|Stealth].time`, printed with `%.9g`;
- the `total_volumes_per_extruder` map.

Tests run it as `ARES_PRINT_STATISTICS_BIN` through `OrcaRunner`, pinned to
one CPU; see `tests/parity/summary/README.md`.

## split.cpp — source-level split oracle

`split.cpp` loads a Bambu 3MF through `Model::read_from_archive`, reproduces
Native Split to Objects and Split to Parts model mutations, stores the result
with `store_bbs_3mf`, reloads that archive, and slices it through `Print`.
`split-fixture.py` copies the source shell twice along X so one model volume
contains three disconnected shells.

The object path follows `Plater.cpp:10992-11035`, including the clone,
`ModelObject::split`, source removal, batch reload, and
`load_model_objects`' `ensure_on_bed(false)` path at `Plater.cpp:10382-10390`.
The split implementation carries naming, config, instance copies, instance
offsets, assembly transforms, and source resets from `Model.cpp:2286-2343`.

The parts path follows `Plater.cpp:11047-11049` into
`GUI_ObjectList.cpp:3082-3095` and `Model.cpp:2962-3027`. Tree rebuilding,
selection, busy-cursor, snapshot, expansion, and notification calls are GUI
operations. The probe keeps the model-data `input_file.clear()` operation and
skips those GUI operations.

Build with the pinned toolchain using `split.nix` and
`ORCA_BUILD_TASKSET=0-3`. Set `ORCA_SPLIT_SEEDED=1` and
`ORCA_REPLAY_SEED=0` for the deterministic seeded lane. The binary accepts
`split-actions objects|parts input.3mf resources data-dir output.3mf output.gcode output.json`.

## center.cpp — source-level Center oracle

`center.cpp` loads a Bambu 3MF through `Model::read_from_archive`, applies
the Center object menu displacement to the first object, stores the result
with `store_bbs_3mf`, reloads that archive, and slices the whole model
through `Print`. `center-fixture.py` moves the split fixture's build-item
instance translation off centre. A `control` mode stores and slices without
the action.

The displacement follows `Selection::center` (`Selection.cpp:539-552`): the
first plate's centre origin (`PartPlate.cpp:4258-4268`, from `get_bed_shape`
at `PrintConfig.cpp:13808`) minus the object's world bounding-box centre in
XY, z unchanged, applied with `ModelObject::translate_instances`
(`Model.cpp:1923-1928`). The bounding box merges every model-part volume's
transformed mesh box over all instances, the box `Selection::get_bounding_box`
(`Selection.cpp:994-1006`) merges from the volumes' convex hulls. Snapshot,
selection and notification work is GUI-only and skipped.

Build with the pinned toolchain using `center.nix` and
`ORCA_BUILD_TASKSET=0-3`. Set `ORCA_CENTER_SEEDED=1` and
`ORCA_REPLAY_SEED=0` for the deterministic seeded lane. The binary accepts
`center-actions control|center input.3mf resources data-dir output.3mf output.gcode output.json`.

## drop.cpp — source-level Drop oracle

`drop.cpp` loads a Bambu 3MF through `Model::read_from_archive`, applies
the Drop object menu displacement to the first object, stores the result
with `store_bbs_3mf`, reloads that archive, and slices the whole model
through `Print`. `drop-fixture.py` writes the tracked Ender-3 cube
project with its build-item translation lifted to z=25, the state the GUI
saves after Auto Drop is unchecked and the Object Manipulation Z position
is set: `change_position_value` (`GizmoObjectManipulation.cpp:317-345`)
moves the instance and `do_move`'s re-grounding
(`GLCanvas3D.cpp:5768`) is skipped while `auto_drop` is false. A `control`
mode stores and slices without the action; the lifted fixture cannot be
sliced (empty first layer, `GCode.cpp:2401`).

The displacement follows `Selection::drop` (`Selection.cpp:575-595`): the
minimum `ModelObject::get_instance_min_z` (`Model.cpp:2491-2527`) over the
object's instances, translated by `(0, 0, -min_z)` with
`ModelObject::translate_instances` (`Model.cpp:1923-1935`) when
`|min_z| > 0.001` (`Model.hpp:1967`). There is no `auto_drop` gate.
Snapshot, selection and notification work is GUI-only and skipped.

Build with the pinned toolchain using `drop.nix` and
`ORCA_BUILD_TASKSET=0-3`. Set `ORCA_DROP_SEEDED=1` and
`ORCA_REPLAY_SEED=0` for the deterministic seeded lane. The binary accepts
`drop-actions control|drop input.3mf resources data-dir output.3mf output.gcode output.json`.

## center-multi.cpp — source-level multi-object Center oracle

`center-multi.cpp` loads a Bambu 3MF through `Model::read_from_archive`,
unions every object's instance bounding box (the box
`Selection::get_bounding_box` merges per selected volume,
`Selection.cpp:994-1006`), and applies the Center displacement of
`Selection::center` (`Selection.cpp:539-552`) — selected plate centre
(`Selection.cpp:541`) minus the union centre in XY — to every object's
instances with `ModelObject::translate_instances` (`Model.cpp:1923-1935`),
the write-back `move_to_center` ends in for fully selected instances
(`Selection.cpp:1246-1277`). It stores the result with `store_bbs_3mf`,
reloads that archive, and slices the whole model through `Print`.
`center-multi-fixture.py` writes the two-object archive from the tracked
single-object Center fixture (a second cut-prism object on the same plate);
the committed fixture is that archive's Native resave (`store_bbs_3mf` is
the GUI Save Project writer), probe-verified to the identical model with
saved items at (80, 50, 6) and (120, 80, 6). A `control` mode stores and
slices without the action. Snapshot, selection and notification work is
GUI-only and skipped.

Build with the pinned toolchain using `center-multi.nix` and
`ORCA_BUILD_TASKSET=0-3`. Set `ORCA_CENTER_MULTI_SEEDED=1` and
`ORCA_REPLAY_SEED=0` for the deterministic seeded lane. The binary accepts:
`center-multi-actions control|center-multi input.3mf resources data-dir output.3mf output.gcode output.json`.

## align-front.cpp — source-level Align front oracle

`align-front.cpp` loads a Bambu 3MF through `Model::read_from_archive`,
enumerates every object's instance bounding box (the model-part boxes
`GLGizmoAlignment::get_selected_objects_info` collects,
`GLGizmoAlignment.cpp:594-618` over `instance_box_in_frame` at `:33-44`),
takes the minimum front (`bbox.min.y()`) over the selection as the
reference (`:422-430`), and moves each instance by
`(0, reference - own bbox.min.y(), 0)` when that exceeds `1e-6`
(`:432-440`) with `ModelObject::translate_instance` (`Model.cpp:1930-1935`),
the write-back `Selection::translate` (`Selection.cpp:1758-1772`) ends in
via `GLCanvas3D::do_move`. It stores the result with `store_bbs_3mf`,
reloads that archive, and slices the whole model through `Print`.
`align-front-fixture.py` writes the two-object archive from the tracked
single-object Center fixture (a second cut-prism object at (180, 80, 6) on
the same plate, X spans disjoint before and after the align); the committed
fixture is that archive's Native resave (`store_bbs_3mf` is the GUI Save
Project writer), probe-verified to the identical model with saved items at
(80, 50, 6) and (200, 80, 6). A `control` mode stores and slices without
the action. Snapshot, selection and notification work is GUI-only and
skipped.

Build with the pinned toolchain using `align-front.nix` and
`ORCA_BUILD_TASKSET=0-3`. Set `ORCA_ALIGN_FRONT_SEEDED=1` and
`ORCA_REPLAY_SEED=0` for the deterministic seeded lane. The binary accepts:
`align-front-actions control|align-front input.3mf resources data-dir output.3mf output.gcode output.json`.

## align-back.cpp — source-level Align back oracle

`align-back.cpp` loads a Bambu 3MF through `Model::read_from_archive`,
enumerates every object's instance bounding box (the model-part boxes
`GLGizmoAlignment::get_selected_objects_info` collects,
`GLGizmoAlignment.cpp:594-618` over `instance_box_in_frame` at `:33-44`),
takes the maximum back (`bbox.max.y()`) over the selection as the
reference (`:422-430`), and moves each instance by
`(0, reference - own bbox.max.y(), 0)` when that exceeds `1e-6`
(`:432-440`) with `ModelObject::translate_instance` (`Model.cpp:1923-1935`),
the write-back `Selection::translate` (`Selection.cpp:1758-1772`) ends in
via `GLCanvas3D::do_move`. It stores the result with `store_bbs_3mf`,
reloads that archive, and slices the whole model through `Print`. It
uses the committed Align front two-object fixture. A `control` mode
stores and slices without the action. Snapshot, selection and
notification work is GUI-only and skipped.

Build with the pinned toolchain using `align-back.nix` and
`ORCA_BUILD_TASKSET=0-3`. Set `ORCA_ALIGN_BACK_SEEDED=1` and
`ORCA_REPLAY_SEED=0` for the deterministic seeded lane. The binary accepts:
`align-back-actions control|align-back input.3mf resources data-dir output.3mf output.gcode output.json`.

## align-left-right.cpp — source-level Align left/right oracle

`align-left-right.cpp` loads a Bambu 3MF through `Model::read_from_archive`,
enumerates every object's instance bounding box (the model-part boxes
`GLGizmoAlignment::get_selected_objects_info` collects,
`GLGizmoAlignment.cpp:594-618` over `instance_box_in_frame` at `:33-44`),
takes the minimum left (`bbox.min.x()`) or maximum right
(`bbox.max.x()`) over the selection as the reference (`:422-430`),
and moves each instance by `(reference - own coordinate, 0, 0)` when
that exceeds `1e-6` (`:432-440`) with `ModelObject::translate_instance`
(`Model.cpp:1930-1935`), the write-back `Selection::translate`
(`Selection.cpp:1758-1772`) ends in via `GLCanvas3D::do_move`. It
stores the result with `store_bbs_3mf`, reloads that archive, and slices
the whole model through `Print`. It uses the committed Align front
two-object fixture. A `control` mode stores and slices without the
action. Snapshot, selection and notification work is GUI-only and
skipped.

Build with the pinned toolchain using `align-left-right.nix` and
`ORCA_BUILD_TASKSET=0-3`. Set `ORCA_ALIGN_LEFT_RIGHT_SEEDED=1` and
`ORCA_REPLAY_SEED=0` for the deterministic seeded lane. The binary
accepts:
`align-left-right-actions control|align-left|align-right input.3mf resources data-dir output.3mf output.gcode output.json`.

## align-center.cpp — source-level Align left-right/front-back center oracle

`align-center.cpp` loads a Bambu 3MF through `Model::read_from_archive`,
enumerates every object's instance bounding box (the model-part boxes
`GLGizmoAlignment::get_selected_objects_info` collects,
`GLGizmoAlignment.cpp:594-618` over `instance_box_in_frame` at `:33-44`),
takes the selection (union) bbox center on the mode's axis as the
reference (`align_to_center` `:211` over `get_current_coord` `:559-562`:
`bbox.center().x()` for X, `.y()` for Y), and moves each instance by
`(selection_center - own bbox center)` on that axis — unconditionally,
with no `1e-6` gate (`:221-223`) — via `ModelObject::translate_instance`
(`Model.cpp:1930-1935`), the write-back `Selection::translate`
(`Selection.cpp:1758-1772`) ends in via `GLCanvas3D::do_move`. It
stores the result with `store_bbs_3mf`, reloads that archive, and slices
the whole model through `Print`. It uses the committed Align front
two-object fixture. A `control` mode stores and slices without the
action. Snapshot, selection and notification work is GUI-only and
skipped.

Build with the pinned toolchain using `align-center.nix` and
`ORCA_BUILD_TASKSET=0-3`. Set `ORCA_ALIGN_CENTER_SEEDED=1` and
`ORCA_REPLAY_SEED=0` for the deterministic seeded lane. The binary
accepts:
`align-center-actions control|align-center-x|align-center-y input.3mf resources data-dir output.3mf output.gcode output.json`.

## distribute.cpp — source-level Distribute left-right/front-back oracle

`distribute.cpp` loads a Bambu 3MF through `Model::read_from_archive`,
enumerates every object's instance bounding box (the model-part boxes
`GLGizmoAlignment::get_selected_objects_info` collects,
`GLGizmoAlignment.cpp:594-619` over `instance_box_in_frame` at `:33-44`),
sorts the instances by bbox center on the mode's axis
(`distribute_objects_generic` `:508-511`: `obj.center.x()` for X at
`:258-266`, `.y()` for Y at `:249-257`), and moves only the interior
instances to their equally spaced targets
(`min_coord + i * interval`, `interval = (max_coord - min_coord) / (n - 1)`
at `:513-518`) when the offset exceeds `1e-6` (`:522`) — the endpoints
never move — via `ModelObject::translate_instance`
(`Model.cpp:1930-1935`), the write-back `Selection::translate`
(`Selection.cpp:1758-1772`) ends in via `GLCanvas3D::do_move`. It
stores the result with `store_bbs_3mf`, reloads that archive, and slices
the whole model through `Print`. It uses the committed three-object
distribute fixture. A `control` mode stores and slices without the
action. Snapshot, selection and notification work is GUI-only and
skipped.

Build with the pinned toolchain using `distribute.nix` and
`ORCA_BUILD_TASKSET=0-3`. Set `ORCA_DISTRIBUTE_SEEDED=1` and
`ORCA_REPLAY_SEED=0` for the deterministic seeded lane. The binary
accepts:
`distribute-actions control|distribute-x|distribute-y input.3mf resources data-dir output.3mf output.gcode output.json`.

## align-z.cpp — source-level Align bottom/top oracle

`align-z.cpp` loads a Bambu 3MF through `Model::read_from_archive`,
refuses the Z aligns while any selected object has Auto-Drop on
(the `is_z` gate in `get_items_count`, `GLGizmoAlignment.cpp:749-750`),
enumerates every object's instance bounding box (the model-part boxes
`GLGizmoAlignment::get_selected_objects_info` collects,
`GLGizmoAlignment.cpp:594-619` over `instance_box_in_frame` at `:33-44`),
takes the selection extremum of `bbox.min.z()` (align-bottom) or
`bbox.max.z()` (align-top) (`align_objects_generic` objects branch
`:422-430`), and moves every instance by `reference - own coordinate`
on Z when the displacement exceeds `1e-6` (`:437-439`) via
`ModelObject::translate_instance` (`Model.cpp:1930-1935`), the
write-back `Selection::translate` (`Selection.cpp:1758-1772`) ends in
via `GLCanvas3D::do_move` (whose post-move drop is gated on the same
Auto-Drop flag, `GLCanvas3D.cpp:5768`, so with Auto-Drop off the
translate is the whole mutation). It stores the result with
`store_bbs_3mf`, reloads that archive, and slices the whole model
through `Print`. It uses the committed two-object align-z fixture
generated by `align-z-fixture.py` and resaved by the official oracle
in control mode (the resave is not byte-deterministic, so the fixture
is frozen by sha256 in the spec). A `control` mode stores and slices
without the action. Snapshot, selection and notification work is
GUI-only and skipped.

Build with the pinned toolchain using `align-z.nix` and
`ORCA_BUILD_TASKSET=16-19`. Set `ORCA_ALIGN_Z_SEEDED=1` and
`ORCA_REPLAY_SEED=0` for the deterministic seeded lane. The binary
accepts:
`align-z-actions control|align-bottom|align-top input.3mf resources data-dir output.3mf output.gcode output.json`.

## align-cross-plate.cpp — source-level Align front / Center cross-plate oracle

`align-cross-plate.cpp` loads a Bambu 3MF through `Model::read_from_archive`,
enumerates every object's instance bounding box (the model-part boxes
`GLGizmoAlignment::get_selected_objects_info` collects,
`GLGizmoAlignment.cpp:594-619` over `instance_box_in_frame` at `:33-44`),
and per mode applies the Align front displacement (reference
`bbox.min.y()` over the selection, `align_objects_generic` objects branch
`:422-430`, each instance by `reference - own coordinate` when the norm
exceeds `1e-6` at `:437-439`) or the shared Center displacement to plate 0
(`Selection::center`, `Selection.cpp:539-552`: plate centre minus the
selection union centre in XY, added to every instance by
`move_to_center`, `:1246-1277`), via `ModelObject::translate_instance`
(`Model.cpp:1930-1935`). It uses the committed cross-plate two-object
fixture generated by `align-cross-plate-fixture.py` from the align-front
fixture (object 0 on plate 1, object 1 on plate 2): upstream
`get_items_count(type, false)` (`:719-764`) checks same-plate only inside
the `align_parent` branch (`:752-761`), and Center targets the selected
plate with no same-plate check, so both actions run across the plates. It
stores the result with `store_bbs_3mf`, reloads that archive, and slices
the whole model through `Print`. A `control` mode stores and slices
without the action. Snapshot, selection and notification work is GUI-only
and skipped.

Build with the pinned toolchain using `align-cross-plate.nix`. Set
`ORCA_ALIGN_CROSS_PLATE_SEEDED=1` and `ORCA_REPLAY_SEED=0` for the
deterministic seeded lane. The binary accepts:
`align-cross-plate-actions control|align-front|center-multi input.3mf resources data-dir output.3mf output.gcode output.json`.

## align-centerz-distributez.cpp — source-level Align top-bottom center / Distribute top-bottom oracle

`align-centerz-distributez.cpp` loads a Bambu 3MF through `Model::read_from_archive`,
refuses both Z items while any object has Auto-Drop on (the `is_z` condition in
`get_items_count`, `GLGizmoAlignment.cpp:737-738`, `:749-750`), enumerates every
object's instance bounding box (the model-part boxes
`GLGizmoAlignment::get_selected_objects_info` collects, `:594-619` over
`instance_box_in_frame` at `:33-44`), and per mode either moves every instance to
the selection bbox centre on Z (align-center-z: `align_to_center` objects branch
`:207-228`, `get_current_coord` Z Center `:566-567`, unconditionally, no `1e-6`
threshold) or respaces only the interior instances to equally spaced bbox centres
on Z (distribute-z: `distribute_objects_generic` objects branch `:498-531`, sort
by centre z `:508-511`, `interval = (max - min) / (n - 1)` `:513-516`, interior
only when `|offset| > 1e-6` `:518-529`, endpoints fixed), via
`ModelObject::translate_instance` (`Model.cpp:1930-1935`). It uses the committed
three-object fixture generated by `align-centerz-distributez-fixture.py` from the
distribute fixture (Auto-Drop off in both carriers, instance offsets
(60, 50, 4), (90, 95, -3), (180, 110, -5)) and resaved by the official oracle in
control mode. It stores the result with `store_bbs_3mf`, reloads that archive, and
slices the whole model through `Print`. A `control` mode stores and slices without
the action. Snapshot, selection and notification work is GUI-only and skipped.

Build with the pinned toolchain using `align-centerz-distributez.nix` (which
references `./orca-release/seed.patch` for the seeded lane). Set
`ORCA_ALIGN_CENTERZ_DISTRIBUTEZ_SEEDED=1` and `ORCA_REPLAY_SEED=0` for the
deterministic seeded lane. The binary accepts:
`align-centerz-distributez-actions control|align-center-z|distribute-z input.3mf resources data-dir output.3mf output.gcode output.json`.
## extruder-clip.cpp — source-level undo-restored extruder oracle

`extruder-clip.cpp` loads a Bambu 3MF through `Model::read_from_archive`.
The load sets an object `extruder` that is `0` or above the saved filament
count to `1` (`bbs_3mf.cpp:2376-2384`). In `restore` mode the probe then
writes the requested `extruder` back onto every object. That is the state
`UndoRedo::StackImpl::load_snapshot` (`UndoRedo.cpp:1009-1022`) restores
after a Delete removed the slot: the snapshot's `ModelObject` config, with no
load reset. `loaded` mode slices the load result unchanged.

The probe slices the whole model through `Print::apply`, `validate`,
`process` and `export_gcode` as the CLI does:
- the BBL flag comes from `printer_model` (`OrcaSlicer.cpp:6990-7005`);
- objects are labelled by their loaded ids (`OrcaSlicer.cpp:6583`);
- the `extruder_ams_count` default is added only for more than one nozzle
  (`OrcaSlicer.cpp:6932-6969`).

It does not store or reopen the model. The receipt lists each object's
`extruder` after the load and before the slice.

Build with the pinned toolchain using `extruder-clip.nix` and
`ORCA_BUILD_TASKSET=24-31`. Set `ORCA_EXTRUDER_CLIP_SEEDED=1` and
`ORCA_REPLAY_SEED=0` for the deterministic seeded lane. The binary
accepts:
`extruder-clip-actions loaded|restore extruder input.3mf resources data-dir output.gcode output.json`.

## align-to-plate.cpp — source-level align-to-plate oracle (Move gizmo panel)

`align-to-plate.cpp` loads a Bambu 3MF through `Model::read_from_archive`, builds
the holding plate's parent box from the bed shape exactly as
`GLGizmoAlignment::get_parent_box` (non-parts branch, `GLGizmoAlignment.cpp:664-691`:
plate box ±`SceneEpsilon`, `max.z` from the union box, 0.1 inset on every axis),
refuses Z (the `is_z && align_parent` gate, `:740-741`) and the empty selection
(`can_align(type, true)` needs one item, `:533-536`), and per mode moves the whole
selection by the one shared displacement `reference − union coordinate` on the
axis (extremum modes gated at 1e-6, `:317-324`; centre modes ungated,
`:174-179`) via `ModelObject::translate_instance` (`Model.cpp:1930-1935`). It uses
the committed two-object fixture (`align-front-two-objects.3mf`) for the six X/Y
modes and the one-object fixture (`align-to-plate-one-object.3mf`, generated by
`align-to-plate-fixture.py` by dropping the second object) for the
single-instance case. It stores the result with `store_bbs_3mf`, reloads that
archive for the receipt, and slices the in-memory after-action model through
`Print` (the GUI operation never serializes; the text round-trip rounds the
plate-box inset coordinates). A `control` mode stores and
slices without the action. Snapshot, selection and notification work is GUI-only
and skipped.

Build with the pinned toolchain using `align-to-plate.nix` (which references
`./orca-release/seed.patch` for the seeded lane). Set
`ORCA_ALIGN_TO_PLATE_SEEDED=1` and `ORCA_REPLAY_SEED=0` for the deterministic
seeded lane. The binary accepts:
`align-to-plate-actions control|align-left-to-plate|align-right-to-plate|align-front-to-plate|align-back-to-plate|align-centerx-to-plate|align-centery-to-plate input.3mf resources data-dir output.3mf output.gcode output.json`.

## printable-auto-drop.cpp — source-level Printable / Auto-Drop oracle

`printable-auto-drop.cpp` loads a Bambu 3MF through
`Model::read_from_archive`, applies one mode's check-item mutation,
stores with `store_bbs_3mf`, reloads, and slices the whole model through
`Print` where the result is printable (a floating or fully unprintable
result records a slice error entry instead). The toggle modes reproduce
the object-menu bodies: `ObjectList::toggle_printable_state`
(`GUI_ObjectList.cpp:7172-7227`, negating the first target instance and
setting every instance of an object item / only the target instance) and
`ObjectList::toggle_auto_drop` (`GUI_ObjectList.cpp:7229-7266`, negated
`Selection::get_auto_drop`, shared object flag, `ensure_on_bed(false)`
grounding when enabling, `Model.cpp:1896-1921`). The setter modes
reproduce the multi-object menu bodies: `Selection::set_printable`
(`Selection.cpp:606-635`) and `Selection::set_auto_drop`
(`Selection.cpp:658-685`, no grounding). `printable-auto-drop-fixture.py`
writes the four archives from the grounded two-object fixture; the
committed fixtures are those archives' Native resaves (official oracle
control mode; `store_bbs_3mf` is the GUI Save Project writer),
probe-verified to the identical model: the `auto_drop="0"` metadata
carriers, the `printable="0"` build item and both instances of the
two-instance object survive the resave.
Snapshot, selection and notification work is GUI-only and skipped.

Build with the pinned toolchain using `printable-auto-drop.nix` (which
references `./orca-release/seed.patch` for the seeded lane). Set
`ORCA_PRINTABLE_AUTO_DROP_SEEDED=1` and `ORCA_REPLAY_SEED=0` for the
deterministic seeded lane. The binary accepts:
`printable-auto-drop-actions control|toggle-printable-object0|toggle-printable-instance0-1|toggle-auto-drop-object0|set-printable-all-true|set-printable-all-false|set-auto-drop-all-true|set-auto-drop-all-false input.3mf resources data-dir output.3mf output.gcode output.json`.

## clone-selection.cpp — source-level Clone selection oracle

`clone-selection.cpp` loads a Bambu 3MF through
`Model::read_from_archive`, applies one mode's clone mutation,
stores with `store_bbs_3mf`, reloads, and slices the whole model
through `Print`. The mutation reproduces the model-data half of the
object menu's Clone item (`Plater::clone_selection`,
`Plater.cpp:22529-22535`): `Selection::copy_to_clipboard`
(`Selection.cpp:2113-2162`) snapshots object 0 whole (all instances,
all volumes, the stage-1 field resets at fresh-object defaults),
then each of the 1 or 2 copies is `Model::add_object(*snapshot)`
(`Model.cpp:649-670`) placed at the nearest empty cell of
`GLCanvas3D::get_nearest_empty_cell` (`GLCanvas3D.cpp:6240-6304`)
over the plate-0 build volume, every instance taking the one
displacement (`Selection.cpp:3324-3349`). Snapshot, selection and
notification work is GUI-only and skipped.
`clone-selection-fixture.py` writes the five archives (single,
two-instance, multi-volume with a negative part, per-object
configured, and painting grafted onto the single variant's mesh
triangles); the committed fixtures are those archives' Native
resaves (official oracle control mode; `store_bbs_3mf` is the GUI
Save Project writer), probe-verified to the identical model.

Build with the pinned toolchain using `clone-selection.nix` (which
references `./orca-release/seed.patch` for the seeded lane). Set
`ORCA_CLONE_SELECTION_SEEDED=1` and `ORCA_REPLAY_SEED=0` for the
deterministic seeded lane. The binary accepts:
`clone-selection-actions control|clone1|clone2 input.3mf resources data-dir output.3mf output.gcode output.json`.

## config-rules.nix — `ConfigManipulation` print-settings rules oracle

Compiles the pinned tree's real `ConfigManipulation.cpp` (unmodified) with the stub
wx/GUI headers in `config-rules/stubs/` and the build-time-cut `Tab.cpp:2425-2506`
span. `build-oracle.sh config-rules` builds it; the output is
`bin/config-rules-actions` (with `share/config-rules/source-pin`) and the CI env
variable is `ARES_ORCA_CONFIG_RULES_BIN`. It reads JSON cases from stdin (one per
line) and writes JSON results (calls, dialogs/messages with scripted answers and
changes, final changed keys, changed app config). The recipe has no `.patch`: it
runs a standalone `g++` build phase inside `pkgs.orca-slicer.overrideAttrs` so it
does not depend on the root CMake configure gate (whose base nixpkgs expat is 2.8.2
while v2.5.5 requires 2.10.0).


The `config-rules` probe also accepts a `sequence_id` on successive JSON lines: those
lines reuse one `ConfigManipulation` object and evolving config, so the 3-6 step random
edit sequences compare the support/mixed-sublayer latches, dialog order and final changes
after every step. Dialog answers include `cancel`, and the `load_config` callback re-runs
`update_print_fff_config` on `apply` unless the dialog guard is set, as `Tab::update` does.


The `config-rules` recipe also carries the filament-page spans of the same pinned
`Tab.cpp` (`update_filament_overrides_page`, `TabFilament::toggle_options/update/on_value_change`
and the filament branches of `Tab::on_value_change`) and calls them through
`call: "filament_toggle" | "filament_update" | "filament_change"` with `filament_page` and
`bed_type`. The recipe imports the shared `expat.nix`/`common.nix` (Expat 2.10.0).

## Programs of the CI image

`scripts/ci/oracles.tsv` lists every program of the CI image. A new program
needs its recipe `<name>.nix` here and one row in that table: the build matrix,
the image and the variables of the tests follow from the row.

The recipe installs the program below `bin/`, writes the pinned commit to
`share/<name>/source-pin` and leaves no reference to the source tree in the
result (`nix-store -q --references`), otherwise the image carries the whole
source. Tests can use the program after `oracles-build.yml` has built the image
and its digest stands in `scripts/ci/oracle-image.env`.
