# Native plater align to plate for a selection (Move gizmo panel, `align_parent=true`)

This specification ports the model-data behavior behind the Move
gizmo panel's align-to-plate mode: the panel's reference combo
(`GizmoObjectManipulation.cpp:954-975`) offers "Selection" and, as
the last mode, "Plate" (`:956-959`); in plate mode its align
buttons call `align_objects(type, true)`, moving the whole
selection as one rigid set so its union bounding box meets the
holding plate's box on the type's axis. The source boundary is
OrcaSlicer v2.5.0 at `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.
It follows the shipped Align/Distribute slices
(`2026-12-12-plater-align-front.md` through
`2026-12-12-plater-align-centerz-distributez.md`): the object menu
only ever aligns within the selection
(`GUI_Factories.cpp:2429-2435` calls `align_objects(type)` with
`align_parent=false`), which is why this behavior is gizmo-panel
only upstream and was deferred by every menu slice. The Rust
destination is one parameter on the existing `PlaterSession::align`
operation in `crates/ares-core/src/plater/align.rs`: an exhaustive
`AlignParent` (`Selection` / `Plate`) choosing the reference box
and the count gate, with the extremum/centre shift body shared.

## Upstream boundary

The Move gizmo panel is `GizmoObjectManipulation`'s move window:
the align section (`src/slic3r/GUI/Gizmos/GizmoObjectManipulation.cpp:929-1055`)
renders a mode combo ("Reference for alignment", `:958-975`)
whose last entry aligns to the parent — "Object" for a parts
selection, "Plate" otherwise (`:956-959`). Selecting enough items
to align within the selection makes "Selection" the default
(`:961-965`); below two items the combo drops "Selection" and
forces plate mode (`:966-968`), and `reset_align_state`
(`:749-753`) applies the same rule when the tool opens. Each align
icon is enabled by `can_align(type, m_align_to_parent)` in plate
mode (`:988`) and dispatches `align_objects(type, m_align_to_parent)`
(`:1009`); distribute icons exist only in selection mode
(`:1045-1053`). No other caller passes `align_parent=true`: the
object menu's `run` lambda calls `align_objects(type)` with the
default false (`GUI_Factories.cpp:2429-2435`), and a grep of
`src/slic3r/GUI` finds no other `align_objects(` call site.

1. Dispatch and gates: `GLGizmoAlignment::align_objects(type,
   align_parent)` (`src/slic3r/GUI/Gizmos/GLGizmoAlignment.cpp:57-76`)
   is gated by `can_align` (`:533-536`):
   `get_items_count(type, align_parent) >= (align_parent ? 1 : 2)`.
   Extremum types ride `align_objects_generic` (`:277-445`); the
   centre types ride `align_to_center` (`:136-228`). Z to plate is
   unreachable: `get_items_count` returns 0 for
   `is_z && align_parent` ("Aligning to the plate is available in
   X and Y only", `:740-741`), so only the six X/Y types
   (X_MIN/X_MAX/Y_MIN/Y_MAX/CENTER_X/CENTER_Y) have a plate form.
   The same-plate check sits only in the `align_parent` branch:
   every selected instance must be on the plate holding the
   selection (the first found, `:752-761`). On this path
   `reference_basis(true)` is the identity for a non-parts
   selection (`:585`), so the world axes apply. The parts
   ("Object") branches (`:147-163`, `:284-308`) are deferred.
2. Reference box: `get_parent_box` (non-parts branch, `:664-691`)
   takes the holding plate's `get_plate_box()` (`PartPlate.hpp:600`
   → `get_build_volume()` with `use_share=false`,
   `PartPlate.cpp:5255-5276`: the plate shape bbox expanded by
   `SceneEpsilon` 1e-4, `BuildVolume.hpp:110`/`libslic3r.h:57`;
   the shape bbox is `calc_bounding_boxes`, `PartPlate.cpp:608-613`),
   overrides `max.z` with the selected instances' union max.z
   (`:685`), then insets every axis by 0.1 (`:686-688`, "Keep the
   aligned objects off the plate edge").
3. Extremum mutation (`align_objects_generic` align_parent objects
   branch, `:310-326`): `reference_coord =
   get_current_coord(operation_name, parent_box)` (`:282-283`;
   `get_current_coord` `:544-568` reads `bbox.min`/`bbox.max` on
   the axis), `current_coord` the same coordinate of the union of
   the selected instance boxes (`get_selected_objects_info`
   `:594-619` over `instance_box_in_frame` `:33-44`, `:317`), and
   one shared displacement `reference - current` on the axis
   (`generate_displacement` `:570-581`) applied to every selected
   instance via `apply_transformation` (`:704-706`) =
   `Selection::translate(object_idx, instance_idx, displacement)`
   (`Selection.cpp:1758-1772`) when its norm exceeds 1e-6
   (`:320-324`). Unlike selection aligns, instances keep their
   relative placement.
4. Centre mutation (`align_to_center` align_parent objects
   branch, `:165-181`): the reference is the parent box centre on
   the axis (`:143-144` over `get_current_coord`), the current
   coordinate is the union bbox centre (`:174`), and the same
   shared displacement is applied unconditionally (`:177-179`) —
   no 1e-6 threshold, matching the ported selection-centre path.
5. Both end in `finish_operation` (`:709-718`) → `GLCanvas3D::do_move`,
   which writes offsets back via `ModelObject::translate_instance`
   (`src/libslic3r/Model.cpp:1930-1935`). Snapshot, selection and
   notification work is GUI-only; the hover preview
   (`GLGizmoMove.cpp:354-368`, drawing `get_parent_box`) is
   rendering only. No post-move drop is modeled beyond that
   write-back, as in the shipped aligns.

## Rust destination

`PlaterSession::align(objects, align_type, parent)` in
`crates/ares-core/src/plater/align.rs` with `parent: AlignParent`
(`Selection` / `Plate`, exhaustive). The shipped selection aligns
are `parent = Selection` with unchanged behavior; the shipped
`align_front` convenience becomes the selection call.

- The selection is a set of object indices; duplicates collapse.
  Every listed object must exist and have at least one instance
  (the shipped `selected_instances`).
- `Selection`: at least two selected instances and no plate
  condition (the shipped path).
- `Plate`: the six X/Y types only — Z types are refused (boundary
  1); at least one selected instance; every selected instance
  must sit on the one plate holding the selection (the first
  instance's plate, found through the session plate list). The
  reference box is that plate's `plate_box` (the shipped
  `PartPlate::get_build_volume` port in `plate_list.rs`, shape
  bbox ± `SCENE_EPSILON`) with `max.z` taken from the union bbox
  and every axis inset by 0.1. A refusal returns the same error
  as the too-few-instances case (the disabled panel button); no
  distinct message is invented. The Auto-Drop condition is a
  selection-path Z condition and does not apply here (no Z type
  is reachable in plate mode).
- Coordinates are each instance's model-part bbox through
  `selection::instance_bounding_box` (the counterpart of
  `instance_box_in_frame`); an instance with no model-part volume
  is refused exactly as the shipped selection aligns refuse it
  (one shared body). The union coordinate is the min/max/centre
  of the type over the union bbox. In selection mode the
  reference is that union coordinate and each instance shifts by
  `reference - own coordinate`; in plate mode the reference is
  the parent box's min/max/centre on the axis and every instance
  shifts by the one shared `reference - union coordinate`. The
  extremum path gates shifts at `MIN_DISPLACEMENT` 1e-6
  (`align.rs:30`); the centre path is ungated. Each move goes
  through `selection::translate` (the `Selection::translate`
  counterpart) with the plate notifications the shipped aligns
  already make. The other axes are unchanged.

The WASM `PlaterSession` align binding gains the parent choice on
the existing typed method (a parent code beside the type codes —
0 = selection, 1 = plate — rather than a second binding); the
worker protocol's align edit carries the parent with the type and
object list, and the public TypeScript declarations expose it with
the selection default, so the shipped menu callers are unchanged.

The web Move panel (`ObjectManipulation.tsx`, the
`GizmoObjectManipulation` analogue for the selected object's first
instance) gains the upstream reference combo: "Selection" and
"Plate", with "Selection" dropped and plate mode forced below two
instances of the panel object (`:961-968`), and the six X/Y align
actions enabled per mode (`can_align(type, false)` ≥2 for
selection, `can_align(type, true)` ≥1 for plate), disabled while
slicing. The actions call the panel object through the same
`align` operation; the Z icons and the distribute row stay
panel-absent in this slice (upstream shows them, but the align
reference is this slice's boundary and the menu already carries
the Z/distribute selection actions).

## Oracle and tests

The standalone oracle is `tools/chain-probe/align-to-plate.cpp`.
It loads a 3MF through `Model::read_from_archive`, builds the
parent box from the bed shape exactly as boundary 2, refuses Z
and the empty selection, and per mode applies the one shared
displacement to every instance — extremum gated at 1e-6, centre
ungated — stores the result with `store_bbs_3mf`, reloads it for
the receipt, and slices the in-memory after-action model through
`Print` (the GUI operation never serializes, and the 3MF text
round-trip rounds the plate-box inset coordinates). A `control` mode stores
and slices without the action.

The tracked fixtures are
`tests/parity/planar-cut/align-front-two-objects.3mf` (two
objects, instance offsets (60, 50, 6) and (180, 80, 6), union
x 55..225 / y 43..87, shipped by the Align front slice) and
`tests/parity/planar-cut/align-to-plate-one-object.3mf` (the same
mesh as the single first object, for the single-instance plate
case the selection menu can never reach). The one-object fixture
is generated from the two-object fixture by
`tools/chain-probe/align-to-plate-fixture.py`, which drops the
second object from the model and its settings entries. The parent
box is x 0.5999..270.4001 (centre 135.5), y 1.0999..270.9001
(centre 136) over the fixture's printable area. Expected shared
displacements: left −54.4001 X, right +45.4001 X, front −41.9001 Y,
back +183.9001 Y, centre-X −4.5 X, centre-Y +71 Y, with relative
placement preserved. The parity tests drive the public web
session, run the six plate aligns through the typed binding, and
compare the instance matrices and the whole G-code against the
probe in both official and seeded lanes, including the
single-instance align through the panel-only case; a separate web
test drives the panel combo and buttons through the real
`ObjectManipulation` panel. The shipped align tests keep passing
through the existing binding codes with the selection parent.

## Deferred scope

- Align to the "Object" parent for parts selections (boundaries
  1/3 parts branches, reference = the instance box) and
  parts/volume-mode aligns generally, including cut-object parts.
- Object-coordinate-system alignment (`reference_basis`
  non-identity) on either path.
- The panel's Z align icons and distribute row, the menu's
  aligns for a multi-object selection through the panel (the web
  panel acts on its one selected object; the core operation
  takes the object list), and the gizmo hover preview
  (`GLGizmoMove.cpp:354+`).
- GUI snapshots, selection and notification work around the
  actions (the web panel takes the same snapshot the shipped
  menu aligns take).
