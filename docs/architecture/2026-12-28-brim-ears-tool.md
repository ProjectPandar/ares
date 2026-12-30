# Brim Ears tool

This specification ports OrcaSlicer's painted brim-ears editor. The upstream
boundary is OrcaSlicer v2.5.0 at `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`:
`GLGizmoBrimEars` (`src/slic3r/GUI/Gizmos/GLGizmoBrimEars.cpp`), `BrimPoint`
(`src/libslic3r/BrimEarsPoint.hpp`), `Polygon::convex_points`/`concave_points`
(`Polygon.cpp:235-331`), `ExPolygon::overlaps` (`ExPolygon.cpp:164-188`), and
`ModelObject::split` (`Model.cpp:2220-2347`). The core work lands in three
slices: (a) core geometry and manual editing, WASM bindings and web state;
(b) the gizmo panel, picking, rendering and gesture routing; (c) automatic
generation. All three slices are implemented; the toolbar button is enabled for
a single selected full instance and automatic generation is wired to the
session.

## Merge rule correction

`Project::split_object` (`crates/ares-core/src/project/domain/split.rs`)
cloned the source object and therefore kept its `brim_points`. Upstream
`ModelObject::split` constructs every result with `m_model->add_object()` and
never copies the source `brim_points`; splitting to objects loses painted ears.
Slice (a) clears the copied points on every split result. The chain probe
`tools/chain-probe/split.cpp` calls the original `ModelObject::split`, and the
split parity test compares a project carrying `Metadata/brim_ear_points.txt`
against the probe's stored project.

## Geometry boundary

All geometry lives in `crates/ares-core/src/brim_ears/` and is called by the
gizmo session and by the probe tests:

- `first_layer_slicer` (`GLGizmoBrimEars.cpp:979-1013`): slice selected
  `MODEL_PART` and `NEGATIVE_VOLUME` meshes with the active instance transform
  times each volume transform, flip triangles when the rotation determinant is
  negative, slice at world z = 0.1 mm with `Regular` mode, closing radius 0.1 mm,
  extra offset 0.05 mm and resolution 0.01 mm, run `make_expolygons`
  (`union_ex`, `offset2_ex(0.1, -0.05)` miter/3, simplify 0.01), union parts,
  union negatives, and subtract negatives. The result is not centered.
- `get_detection_radius_max` (`:1041-1089`): only contours are scanned, using
  the 10 mm-up/1 mm-down Douglas-Peucker loop, clamped to 100 mm.
- `make_polygon` (`:1177-1192`): transform the `f32` point with the instance
  matrix, scale the radius by `1e-6` then truncate to `coord_t`, build the
  rounded 24-gon with centre truncation.
- `find_single` (`:1194-1238`): greedy map-key order; an ear is accepted when
  its polygon overlaps the current first layer (boundary intersection or
  contour-front-point containment); accepted ears are unioned into the model
  polygons. Remaining entries get `is_error`.
- `generate_points` (`:961-978`): Douglas-Peucker with tolerance
  `detection_radius / 1e-6`, assigning the simplified closed list even when it
  has at most four points, then `convex_points`/`concave_points`.
- `auto_generate` (`:1015-1039`): implemented by `brim_ears::auto_generate`
  and the session's per-area methods. Per `ExPolygon`, `brim_ears_auto_generate_area`
  generates the outer contour first and then each reversed hole, rounds the
  world XY through `f32` at z = -0.0001, maps through the inverse instance
  matrix, refuses duplicates, and writes the model when a point is added;
  `brim_ears_auto_generate_finish` runs `find_single` once after all areas.
  Existing entries are never cleared first. The web takes one
  `"Auto generate brim ear"` snapshot before each area even when no point is
  added (`state.ts`), so one undo reverts the last `ExPolygon` and repeated
  generation takes a no-op snapshot.

The large-bed global scale is out of scope: upstream
`Plater::priv::set_bed_shape` (`Plater.cpp:15004-15011`) switches
`SCALING_FACTOR` to `1e-5` when the largest bed dimension exceeds
`LARGE_BED_THRESHOLD = 2147` mm, while this port stays on the normal `1e-6`
scale.

## Manual editing and state

A per-session `BrimEarsEdit` owns the editing cache (`entries` in insertion
order with `selected`, `normal`, `is_error`), `m_new_point_head_radius`,
`m_max_angle = 125`, `m_detection_radius = 1`, `m_selection_empty`,
`m_first_layer` and `m_detection_radius_max`. Opening targets the active
instance; slicing and persistence use the object's point list with instance 0
(`brim_ear_centers`), following upstream. Editing is available for a single
full instance, with no outside-volume restriction (the upstream check is
commented out).

Operations and model writes follow the upstream file:

- add: `world = instance * pos_on_object`, `world.z = -0.0001`,
  `object = inverse(instance) * world`; reject a duplicate when all three `f32`
  position components are equal and `abs(radius - existing) < 1e-4`; append and
  update the model.
- select: selecting one ear sets the new-point radius to its radius; selecting
  none clears `selection_empty`; selecting all sets all selected and takes the
  first ear's radius. Selection itself writes no model.
- drag: update x/y in object space (z unchanged), set normal to +Z, revalidate;
  release does not write the model, which follows the cache on close or the next
  `update_model_object` (add/delete/radius/auto), as upstream. The `Move support
  point` snapshot takes the pre-drag cache and old model first (`on_stop_dragging`).
- delete: remove selected entries, clear selection, revalidate, write model.
  Delete All selects all first and deletes under one snapshot.
- radius: wheel up/down changes the new-point radius by ±0.1 clamped to
  `[0.1, 100]`; selected ears take the radius and the model is updated. Slider
  edits update selected ears continuously; the numeric drag changes only the
  new-point radius.
- bad input closing: leave writes the cache back to `brim_points` under the
  leave step.
- selection rectangle (`:462-487`): screen containment
  (`GLSelectionRectangle::contains`) followed by the unobscured rule of
  `MeshRaycaster::get_unobscured_idxs` (`MeshUtils.cpp:506-551`) against the
  selected instance's `MODEL_PART` meshes: a ray from the ear point (offset by
  `EPSILON = 1e-4` toward the camera) and from its cone base
  `position + normal` selects or deselects the ear only when one of the two is
  unobscured. The browser spec covers one visible and one hidden ear in the
  same rectangle.
- activation: `is_single_full_instance` allows a single selected copy of a
  multi-copy object; the toolbar and `E` shortcut use `selectedInstance` (null
  only for single-instance objects).
- panel inputs (`:704-760`): Brim ear radius, Max angle (0–180) and Detection
  radius (0–`detection_radius_max`) each have a slider and a number field; the
  Detection radius slider max is `static_cast<int>(detection_radius_max)`.
  Auto-generate is always enabled and keeps its tooltip "Generate brim ears
  using Max angle and Detection radius".
- `Ctrl` + left press with no hovered ear is consumed by the tool (`:420-430`);
  it neither clears the selection nor starts a rectangle or scene drag.

Default radius is `clamp(float(get_abs_value("initial_layer_line_width",
nozzle_diameter) * 8.0), 0.1, 100.0)` using the edited printer's first nozzle
and the edited print preset; the session applies its global process overrides.

The web state module `web/app/src/viewport/brimEars/state.ts` owns the active
target, selection actions, pending radius-change snapshot and drag snapshot; it
calls the WASM session bindings and refreshes the scene/layout. The model-visible
snapshot names and ranges are exactly:

- `Add brim ear` once before a click adds a point (including a rejected
  duplicate).
- `Delete brim ear` once for remove selected / remove all / right-click.
- `Move support point` once after a drag only when position changed.
- `Change brim ear radius` once per wheel/slider radius sequence.
- `Auto generate brim ear` once per `ExPolygon` area.
- `Brim ears edit` on leaving the tool, even unchanged.

The warning link "Set the brim type of this object to \"painted\"" sets the
object `brim_type` to `painted` without an undo snapshot, as upstream. Warning
texts and panel labels are copied from `GLGizmoBrimEars.cpp:89-112,783-830`;
the disabled tool name is `Brim Ears:\nPlease select single object.`. Delete
and Ctrl+A are not dispatched to this tool in 2.5.0 (`GLGizmosManager.cpp:571-
577,881-892`).

## Probe and verification

`tools/chain-probe/brim-ears.{nix,cpp,patch}` builds a new oracle variant
`brim-ears` (built by `scripts/ci/build-oracle.sh`, listed in the CI oracle
workflow and image packaging). The build recipe runs `brim-ears-cut.py` on the
pinned `GLGizmoBrimEars.cpp` and compiles the exact extracted bodies of
`generate_points`, `first_layer_slicer`, `get_detection_radius_max`,
`make_polygon`, `find_single`, `add_point_to_cache` and `auto_generate`; no
upstream function is retyped into the repository or probe. The probe stub only
supplies the snapshot counter and an empty `update_model_object` so the
extracted `auto_generate` runs verbatim. The probe accepts JSON scenes (meshes,
transforms, points, query parameters) and emits first-layer polygons, detection
radius, polygon checks, error flags, generated points, and auto-generated
entries, errors and snapshot counts (with an optional repeat pass for duplicate
rejection).

Parity tests in `crates/ares-cli/tests/orca_parity/brim_ears_geometry.rs` run
at least 300 randomized scenes through the probe and the Ares core API,
covering holes, thin walls, two volumes, a negative volume, rotation,
mirroring, unequal scaling, points outside the first layer, chains of ears
that validate one another, and radii 0.1 and 100. Its `auto` submodule runs
180 randomized scenes through the extracted `auto_generate` with varied
radius, angle and detection radius, including a repeat pass on every third
scene for duplicate rejection, and compares entries, normals, errors and
snapshot counts bit-for-bit. Every first-layer polygon, ear polygon, error flag and generated point matches
the probe exactly. An exact identity instance/volume transform uses
`TriangleMeshSlicer.cpp:2017-2022`'s single-precision `scaled<float>(p)`
(`p / float(SCALING_FACTOR)`); the non-identity path prescales the transform
in double precision (`:1978-1993`, `:2023-2026`), and the two paths differ by up to a quarter
of a lattice unit before slicing on tie coordinates. The probe binary path comes
from `ARES_ORCA_BRIM_EARS_BIN`; tests fail when `ARES_REQUIRE_ORCA=1` and the
probe is missing. Additional tests at the end of the project use original
GUI-saved project scenes supplied separately (TODO 668) to compare the
regenerated `Metadata/brim_ear_points.txt` and G-code. The GUI scenes 2–4
(holes, rotated/scaled instance, second copy of a multi-copy object) regenerate
byte-identical brim ears and item transforms through the session auto-generate
calls (`compare/result.txt`).

## Included and deferred

Slice (a) includes the core geometry functions, per-session editor state and
all manual add/select/drag/delete/radius operations, exact point persistence
through `PlaterEdits`, WASM bindings and the pure web state module, the split
points repair, and the brim-ears probe with randomized geometry tests.

Slice (b) includes the panel (`web/app/src/viewport/brimEars/BrimEarsPanel.tsx`),
the three.js ear marks and selection rectangle (`overlay.ts`), picking and gesture routing
(`tool.ts`), and the toolbar/keyboard entry for a single selected full instance.

Slice (c) includes core and session auto-generation, the WASM/worker/web calls,
the per-`ExPolygon` snapshots, the enabled Auto-generate button and the
detection-radius slider maximum.

Large-bed `1e-5` scaling is deferred; GUI-saved scene replay is deferred to
TODO 668.
