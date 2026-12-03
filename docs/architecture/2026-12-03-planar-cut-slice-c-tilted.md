# Planar Cut Slice C tilted frame

Extend Cut at `d8a0ec52c` to accept a tilted plane for an FFF project containing one selected full instance with one solid volume. The plane has a center in bed millimetres and an oriented orthonormal frame, including the axes within the plane. Keep the scalar bed Z form for horizontal calls. This slice covers the existing session operation, the WASM boundary, and generated or rejected plate slices.

## Deferred Cut paths

Deferred work includes connectors and dowels, cuts involving several instances or volumes, modifier and negative volumes, and the non-planar dovetail cut (`Cut::perform_with_groove`). Other deferred `CutUtils` and `GLGizmoCut` paths include Cut to parts, contour selection, painting preservation and cut metadata, and interactive gizmo rendering, dragging, snapping, and connector editing. This deferral also applies to any remaining upstream Cut paths outside the single-solid planar operation specified here.

## Orca cut and placement

At Orca pin `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`, `GLGizmoCut.cpp:1799–1803` updates the plane rotation. `GLGizmoCut3D::get_cut_matrix` at `:3503–3518` constructs `C = T(center − instance_offset) * R` in the selected FFF instance frame. At `:3620–3637` the GUI passes `C` and the After Cut flags to `Cut::perform_with_plane`.

`CutUtils.cpp:78–98,339–367` applies `C⁻¹ * instance_without_offset * volume`, accounts for left-handed winding, and calls `cut_mesh` at cut-space Z = 0. `CutUtils.cpp:59–75,193–215` applies `C` to the retained geometry before centering the result volume. Use the existing cut-space facet splitting and cap triangulation in `crates/ares-core/src/geometry/cut_mesh.rs`. The project adapter in `crates/ares-core/src/project/domain/cut.rs` owns the frame conversion, result volumes, and placement.

The selected-instance rotations from `CutUtils.cpp:217–289` are given below. `R` is the plane rotation and `F` is a half-turn about X. The existing Keep orientation choice uses identity. The order of `F * R⁻¹` is significant when the plane tilts about two axes.

| Kept half | Place on cut | Flip |
|---|---|---|
| Upper | `R⁻¹` | `F` |
| Lower | `F * R⁻¹` | `F` |

Install the results through the existing core Plater cut operation, keeping metadata, plate membership and instance XY. Orca `Plater.cpp:19480–19508,10390` calls `ensure_on_bed(false)` during installation. The drop follows the final instance rotation and uses the transformed mesh minimum Z, including the volume transform. Replay uses the installed transforms.

Expose the frame through the existing `PlaterSession.cut` plane argument alongside the numeric height form, carrying it through the existing worker and WASM request. The frame consists of a finite `(x, y, z)` center and a proper, orthonormal 3×3 rotation in column-major order. Validate the frame at the public boundary and complete the calculation of all results before changing the session.

## Public verification

Use `tests/parity/planar-cut/cut-frustum.3mf`. The pinned export probe calls `Cut::perform_with_plane` with center `(136.25, 134.75, 5.5)` mm and the rotation from Orca roll, pitch, yaw `(-18, 12, 0)` degrees. The horizontal upper control uses center `(135.5, 136, 5)` mm and identity rotation. The native geometry of each of the five exports contains one closed half with an eight-vertex, six-triangle cap. The space for comparison is the final placed geometry. Compare ordered mesh data and the volume and instance transforms against the probe 3MF, and check the world-space cap and bed bounds using the precision of the exported mesh. Both Place on cut caps lie on the bed. Both Flip caps retain their tilt.

The browser calls public `PlaterSession.cut`, observes the installed replacement through `scene`, and slices public plate 1. For Tilted Upper Place on cut, Upper Flip and the horizontal upper control, `official` and `seeded` slice the exact Native probe archive. The live browser slice must match both lanes in ordered G-code using only `web/e2e/orcaGcode.ts` normalization. Retain the receipts and streams. Keep the accepted Slice A and B horizontal cases as controls.

For Tilted Lower Place on cut, verify the live mesh, transforms and bounds against the Native cut receipt and 3MF. For G-code, save with `PlaterSession.saveProject`, reopen those bytes in a new browser session, and slice plate 1. Slice that same saved archive with each Native lane. Require the same strict ordered comparison to both lanes.

The lower Place G-code check is for the reload path. In the live GUI, `CutUtils.cpp:59–75` and `Model.cpp:1389–1400,2793–2809` retain the center as a volume transform. `Plater.cpp:19480–19492,11429–11442` installs and slices the live objects. Only the archive import moves the sole volume's offset into the instance (`bbs_3mf.cpp:2337–2358`). The pinned CLI rejects Cut and the implementation is commented out (`OrcaSlicer.cpp:5164–5180`), so neither CLI lane is an oracle for the live lower Place stream. In the frustum witness, the live Ares slice and CLI reload differed on 25 of 5,146 normalized lines, starting at line 1,132 with `;WIDTH:0.651334` versus `;WIDTH:0.651332`, a difference of two millionths of a millimetre. Preserve the live scene's offset decomposition during slicing.

Tilted Lower Flip must first complete the cut and match the exported Native replacement geometry. Slicing plate 1 then fails in both Native lanes with result code `-100`, process exit 156, and an empty first layer. Orca reports the condition in `GCode.cpp:2401`. The browser must observe the empty-first-layer failure class from the public slice request, with no G-code result. Use the existing slice error transport. Retain both CLI receipts and the public slice error.

Run the committed browser tests against the implementation at `d8a0ec52c` first. It can execute the horizontal control and its scalar request cannot represent the tilted frame. Verify the Native cut geometry for each case before calling the browser cut method. The lower Place Native slice comparison follows the browser cut and save because it uses that saved archive. Record the first failed public operation for each case so that a missing tilted cut and the expected slice-time rejection are distinguishable. Use the existing test time budgets with zero retries.
