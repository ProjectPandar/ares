# Cut one centered dovetail groove

At OrcaSlicer `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`, the Cut gizmo exposes Dovetail mode for a solid instance without connectors (`src/slic3r/GUI/Gizmos/GLGizmoCut.cpp:247,567–582,2915–2967`). Its cut dispatch calls `Cut::perform_with_groove` with the cut matrix, groove dimensions, rotation, count, gap, and bounding radius (`GLGizmoCut.cpp:3603–3637`).

## Fixed geometry

Slice one takes a horizontal identity frame through the XY center of one ordinary solid volume with one instance. It keeps both halves, with Place on Cut for the upper and Keep Orientation for the lower. The Cut request carries a `groove` object with six required numeric fields.

| Field | Required value |
| --- | ---: |
| `depth` (mm) | 1 |
| `width` (mm) | 4 |
| `flapAngleDegrees` | 60 |
| `grooveAngleDegrees` | 0 |
| `depthTolerance` (mm) | 0.1 |
| `widthTolerance` (mm) | 0.1 |

This geometry has one centered groove. Orca's 10 mm initial gap has no effect at count one. At the source pin, the GUI initializes depth from the camera's inverse zoom (`GLGizmoBase.hpp:25`, `GLCanvas3D.cpp:10373`, `GLGizmoCut.cpp:791–798,1968–1983`). An inverse zoom of `1/16` initializes depth to 1 mm and width to 4 mm. The angle and tolerance values follow the GUI initialization and `Cut::Groove` in `src/libslic3r/CutUtils.hpp:38–50`. The headless API takes explicit values and has no camera input.

Check the supplied numbers against the table before narrowing them to Orca's float representation. Reject a different number with a diagnostic naming its field and required value. Unknown fields, missing fields, incompatible output options, nonidentity frames, and off-center XY frames are invalid. Return errors before installing replacements. The groove path requires nonempty results for all cuts that contribute to the two halves.

## Rust boundary

Add the request to `web/packages/ares-wasm-js/src/protocol.ts` and expose its geometry type through `publicExports.ts`. Route it through `crates/ares-wasm/src/plater/transform/cut.rs` to the existing Cut operation in `crates/ares-core/src/plater/cut.rs`. Implement the geometry under `crates/ares-core/src/project/domain/cut/` using the existing planar mesh split for each subcut.

`src/libslic3r/CutUtils.cpp:568–649,667–672,690–734` splits along two horizontal shoulders, cuts the middle strip on two flap planes, and trims the tongue using the depth and width clearances. Keep the subcut order and the mesh transforms and centering of the intermediate solid parts. `CutUtils.cpp:267–314,440–463,756–776` sets the output placement and assembles the pieces into one solid volume for each result. Replace the instance through the existing Cut installer, upper followed by lower, preserving the source plate. Retain the `_A` and `_B` result names and the shared cut identity with checksum 2 and zero connectors (`GLGizmoCut.cpp:3521–3539`). Both meshes must survive project save and reopen.

The next slice covers the flap-width and selected-solid intersection checks from `can_perform_cut`, `has_valid_groove`, and the line endpoints in `its_make_groove_plane` (`GLGizmoCut.cpp:817–873,3422–3471`). A subsequent slice widens the accepted dimensions, angles, and tolerances using the existing request shape and the slider rules (`GLGizmoCut.cpp:2671–2857,2950–2958`). Multiple grooves and spacing use a separate branch of `Cut::perform_with_groove` and `Cut::calculate_groove_width` (`CutUtils.cpp:650–688,779–790`). Tilt, alternate placements, painting, multiple input volumes or instances, and gizmo rendering are outside this slice.

## Verification

Use `tests/parity/planar-cut/cut-frustum.3mf`, bed center `[135.5, 136, 5]` mm, and the table values. Use a pinned headless probe to author the Native groove, then use the official and seeded Native slicers to reopen it and independently slice the upper and lower halves. The plain cut at the same plane is the matching control and its Native G-code differs from the groove in both halves.

Compare Ares' live and reopened geometry, plate membership, cut identity, and complete isolated member G-code against Native. Normalize only the established generator and timestamp metadata. Exercise individual departures from the six fixed values and confirm field-specific diagnostics and identical scene and save results before and after rejection.
