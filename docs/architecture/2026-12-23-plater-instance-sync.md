# Plater: an object's copies follow a move or a tilt

Port of `Selection::synchronize_unselected_instances` and `Selection::ensure_not_below_bed`
(OrcaSlicer 2.5.0, `40ecc66f7`) for the moves and rotations of the plater session. Upstream paths
are relative to `src/slic3r/GUI/` unless noted.

An object has one shape and any number of copies (instances). Upstream keeps all copies at the same
height and with the same tilt; only their X, Y and turn about Z differ. Until this slice only scale
and mirror did so in Ares. A move or rotation changed the edited copy alone, and a move could leave
an object entirely under the bed.

## Upstream boundary

| Upstream | Behaviour |
| --- | --- |
| `Selection.cpp:3045-3099` `synchronize_unselected_instances` | Every unselected copy `j` of a selected copy `i`'s object takes `i`'s Z offset. With the `GENERAL` type its linear part becomes `(old_j · old_i⁻¹) · curr_i`. The first selected copy of an object is the source. X and Y offsets stay. |
| `Selection.cpp:1328-1330` (`translate`) | Type `NONE`: only Z is copied. |
| `Selection.cpp:1425-1435` (`rotate`) | In world coordinates `NONE` when the largest component of the rotation is Z, otherwise `GENERAL`. A zero rotation is `GENERAL`. |
| `Selection.cpp:1445-1470` (`flattening_rotate`, Lay on Face) | `GENERAL`. |
| `Selection.cpp:1693-1697` (`scale_and_translate`, scale and mirror) | `GENERAL`; already ported. |
| `Selection.cpp:3159-3193` `ensure_not_below_bed` | Runs at the end of `translate` only. Every copy on the plater whose model parts all end below `SINKING_MIN_Z_THRESHOLD` (0.05, `libslic3r/Model.hpp:1968`) is raised until its top is at 0.05. Modifiers and wipe towers do not count towards the height. |
| `GLCanvas3D.cpp:5681-5790` `do_move` | Notifies the plates of the selected copies, then drops every copy on the plater that floats, if its object has Auto Drop on. |
| `GLCanvas3D.cpp:5819-5905` `do_rotate` | Notifies the plates of every copy of the selected objects, then drops every copy that floats or did not sink before the edit, if its object has Auto Drop on. For Lay on Face the object counts as not sinking. |

The order is: the edit, the sync, the bed limit (moves only), the plates, the drop.

`(old_j · old_i⁻¹)` is the turn about Z between the two copies, so `j` tilts about its own axis, as
if copy `i`'s edit had been made and `j` then turned to where it stood.

## Rust destination

- `crates/ares-core/src/plater/selection/sync.rs`: `synchronize_unselected_instances` with
  `SyncRotationType`, and `ensure_not_below_bed`. `translate_selection`, `rotate` and `scale` in
  `selection.rs` use them; `scale`'s own sync loop is replaced.
- `crates/ares-core/src/plater/session/transform.rs`: `PlaterSession::translate_instances` and
  `rotate_instances` for several selected copies, with `translate_instance` and `rotate_instance` as
  their one-copy forms, and `lay_on_face`. The steps `do_rotate`, `do_scale` and `do_mirror` share
  are one function.
- `crates/ares-core/src/project/domain/instance_copies.rs`: a copy added by "Add instance" takes the
  object's Auto Drop (`ModelObject::auto_drop`, `Model.hpp:405`), which all copies share. It was
  always off, so an added copy did not drop after a tilt.
- WASM and JavaScript signatures do not change. Every edit already returns all copies.

Several selected copies rotate about the centre of their common bounding sphere
(`m_cache.rotation_pivot`, `Selection.cpp:1391`), as one body.

## Unchanged on purpose

- **Align and Distribute** move through `Selection::translate(object, instance, displacement)`
  (`Selection.cpp:1758-1772`), which has neither step.
- **Auto Orient** turns each copy by itself (`Jobs/OrientJob.cpp:324-325`).

## Not included

- **`mirrored` with `NONE`** (`:3062, 3082`): a move or a turn about Z cannot change an object's
  handedness, and mirror always uses `GENERAL`, so the case does not occur.
- **`RESET`** (`:3077-3081`): only the "Reset rotation" button uses it
  (`Gizmos/GizmoObjectManipulation.cpp:601`), which Ares does not have.
- **Selected parts**: `ensure_not_below_bed` raises the part and not the copy (`:3176-3184`), and
  `synchronize_unselected_volumes` applies. Ares has no operation that moves a part through this
  overload of `translate`; they belong to the panel for a selected part.
- Moving or rotating several selected copies from the web app.

## Expected values

Derived from the formulas above. `Rx`, `Ry` and `Rz` are rotations about X, Y and Z.

The project is `tests/parity/plater-scale/two-instances.3mf`: a 10 mm cube with its offset in its
centre and copies A at (90, 110, 5) and B at (130, 110, 5). Because the offset is the centre of the
box and of the sphere, a rotation of one copy leaves its offset unchanged until the drop.

The "long box" is that cube with Size X or Size Y set to 20, `S = diag(2, 1, 1)` or `diag(1, 2, 1)`.

| Case | Sync | Bed limit | Drop | Result |
| --- | --- | --- | --- | --- |
| A tilted 30° about X | B: `Rx(30°)`, Z 5 | - | Half height is 5·cos 30° + 5·sin 30° = 6.8301270, so both rise by 1.8301270 | Both `Rx(30°)`, Z 6.8301270 |
| A moved by Z -2 | B: Z 3 | Top is at 8, no change | Lowest point is -2, sinking, no drop | Both at Z 3 |
| A moved by Z -20 | B: Z -15 | Top is at -10, raised by 0.05 + 10 = 10.05 | Lowest point is -9.95, no drop | Both at Z -4.95 |
| B turned 90° about Z | A: Z 5, not turned | - | None | A unchanged, B `Rz(90°)` |
| Then, long X box, A tilted 90° about Y | B: `(Rz(90°)·S · S⁻¹) · Ry(90°)·S = Rz(90°)·Ry(90°)·S` | - | Half height is 10, both rise by 5 | A `Ry(90°)·S`, B `Rz(90°)·Ry(90°)·S`, Z 10 |
| Long X box, A turned 90° about Z, then tilted 90° about X | B: `(S · (Rz(90°)·S)⁻¹) · Rx(90°)·Rz(90°)·S = Rz(-90°)·Rx(90°)·Rz(90°)·S = Ry(-90°)·S` | - | Half height is 10, both rise by 5 | A `Rx(90°)·Rz(90°)·S`, B `Ry(-90°)·S`, Z 10 |
| B turned 90° about Z, long X box, A mirrored along X | B: `Rz(90°)·diag(-1,1,1)·S` | - | None | Z 5 |
| B turned 90° about Z, long X box, A laid on its +X face | A: `Ry(90°)·S`, which takes +X to -Z. B: `Rz(90°)·Ry(90°)·S` | - | Half height is 10, both rise by 5 | Z 10 |

A copy tilted about the world Y axis instead of its own would lie flat in the fifth row: B's long
side points along Y after its turn, so it would stay at Z 5.

With Auto Drop off, laying a floating object on a face turns it and leaves its height, since the
drop in `do_rotate` is the only step that changes Z.

Three copies, C added at (110, 150, 5):

| Case | Derivation | Result |
| --- | --- | --- |
| A and B selected, moved by (5, 0, -2) | C takes Z from A | A (95, 110, 3), B (135, 110, 3), C (110, 150, 3) |
| A and B selected, turned 90° about Z | Common centre is (110, 110); (-20, 0) becomes (0, -20) and (20, 0) becomes (0, 20). Type `NONE` | A (110, 90), B (110, 130), both `Rz(90°)`; C unchanged |
| Long Y box, C turned 90° about Z, A and B selected and tilted 90° about X | The common centre has the copies' Y and Z, so their offsets stay. C: `Rz(90°)·Rx(90°)·S`. Half height is 10 | A and B `Rx(90°)·S`, C as given, all at Z 10 |

## Verification

- `crates/ares-cli/tests/orca_parity/plater_instance_sync.rs` checks every row. Where Native can
  slice the result, both lanes also slice the project saved after the edit. That shows that save and
  slice agree with Native; the placement rests on the values above, since the edits have no
  command-line route.
- Not sliced: the 30° tilt (it stands on an edge, so the first layer is empty and Native reports an
  error), the Z -20 move (nothing reaches the first layer) and the floating object with Auto Drop
  off.
- `web/e2e/plateCopies.spec.ts` tilts one copy with the rotation field, checks both copies, undoes
  the edit in one step, redoes it, and compares the sliced plate with both Native lanes.
