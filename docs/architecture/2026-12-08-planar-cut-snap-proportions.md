# Planar Snap bulge and space proportions

Ares fixes the two fractions of its round Snap jaw mesh at Bulge 0.15 and
Space 0.30. OrcaSlicer can author a round Snap with either fraction changed.
Carry the two values through the existing planar Snap operation instead of
introducing a connector kind or a separate cut path.

## Upstream behavior

At OrcaSlicer `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`:

- `src/slic3r/GUI/Gizmos/GLGizmoCut.cpp:2499–2501,2859–2903` exposes the two
  percentages for Snap, bounds Bulge to 5% through Space and Space to 10–50%,
  and converts edited percentages to fractions. The slider calls
  `ImGuiWrapper::bbl_slider_float` with clamping enabled
  (`src/slic3r/GUI/ImGuiWrapper.cpp:869–910`). The defaults are 15% and 30%
  (`GLGizmoCut.hpp:146–147`).
- `GLGizmoCut.cpp:4092–4093,4104–4123` passes Space then Bulge to
  `its_make_snap(1.0, 1.0, space, bulge)` and attaches the result as the
  authored connector tool. `src/libslic3r/TriangleMesh.cpp:1237–1356` builds
  the jaws using those two fractions. `src/libslic3r/CutUtils.cpp:111–136`
  replaces the upper tool with the toleranced cylindrical receiver and
  keeps the authored jaws as a model part on the lower half.

## Ares boundary

Extend the existing `CutSnap` payload in `crates/ares-core/src/plater/cut/one_sided.rs`,
its forwarding in `crates/ares-wasm/src/plater/transform/cut.rs`, and the
exported TypeScript Snap values in `web/packages/ares-wasm-js/src/publicExports.ts`.
The JavaScript fields `spaceProportion` and `bulgeProportion` are fractions,
not percentages. Resolve absent fields to 0.30 and 0.15 independently. Run
the same validation for framed and horizontal Snap entries before changing
the project:

- Space must be finite and in `[0.10, 0.50]`.
- Bulge must be finite and in `[0.05, space]`, using the resolved Space.

The GUI clamps its interactive slider. The typed cut operation takes the
resulting values; it rejects out-of-range requests with a range diagnostic
without changing the scene or archive. For example, a Bulge request of
0.31 at Space 0.30 and a Space request of 0.51 are rejected; the corresponding
GUI slider limits are 0.30 and 0.50, which the API accepts when sent explicitly.

Parameterize the existing `its_make_snap` partial port in
`crates/ares-core/src/project/domain/cut/snap.rs` rather than selecting a new
mesh implementation. Pass the resolved fractions into the jaw calculations;
leave the receiver, dimensions, transforms, tolerance, connector order,
archive metadata and defaults unchanged. The measured slice is a single
round Snap in a horizontal frame. Other connector shapes, edits to existing
connectors and interactive gizmo behavior are out of scope. This slice does
not claim parity for independently editing multiple connectors in the gizmo.

## Verification

Use `tests/parity/planar-cut/cut-frustum.3mf` with an identity cut frame at
bed `[135.5, 136, 5]` mm and one Snap at `[137.25, 134.25, 5]` mm. Radius is
1.5 mm, depth 3 mm and radial/axial tolerances 0.25/0.5 mm. Test Bulge 0.25
with default Space and Space 0.40 with default Bulge independently. Use
the default Snap as the matching control. Compare each whole normalized
upper and lower G-code stream after save/reopen to the pinned Native probe
and CLI in both lanes. The two edited Native cases leave the upper stream
byte-identical to the default but change the lower extrusion moves. The
same cut without connectors is an additional unchanged comparison.

Exercise the upper bounds (Bulge 0.30 with default Space and Space 0.50 with
default Bulge) and reject both below-range values, out-of-range values above
those bounds, and Bulge greater than a supplied Space. For invalid input,
check the range diagnostic and unchanged scene and archive. No geometry
comparison is defined for an unadmitted edit; the Native comparisons use
only admitted fractions.
