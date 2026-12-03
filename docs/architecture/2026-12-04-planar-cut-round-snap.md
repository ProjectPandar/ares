# Planar Cut: one round Snap

Base: `f3e91fbe3b733a7dc81285b2ff9b58d396c3dfdb`. OrcaSlicer pin: `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

## Upstream boundary

- `src/libslic3r/TriangleMesh.cpp:1237–1356` owns `its_make_snap`. The unit mesh builds two closed jaws on opposite sides of a central gap. Each jaw uses base, bulge and tip arcs. The lower piece keeps this mesh; the receiving hole does **not** use it. `src/libslic3r/Model.hpp:262–288` defines the connector type and default proportions.
- `src/libslic3r/CutUtils.cpp:316–370` clones both output objects and dispatches the unprocessed connector separately from the solid split. `process_connector_cut` (`:100–135`) replaces the upper connector mesh with `its_make_cylinder(1, 1, PI / 180)` (`TriangleMesh.cpp:936–976`) as a `NEGATIVE_VOLUME`, and copies the Snap mesh as a `MODEL_PART` in the lower object. `apply_tolerance` (`CutUtils.cpp:28–57`, `CutUtils.hpp:16`) grows the upper hole by both tolerances and breaks through the cut face by 0.05 mm. The lower jaws are not enlarged. `src/libslic3r/Model.cpp:1402–1429,2117–2126` owns volume creation and copying, including centering on creation but not when copying an existing mesh. Retain the existing Cut placements (`CutUtils.cpp:219–300`) and solid-based bed drop (`Model.cpp:1896–1920`).
- `src/slic3r/GUI/Gizmos/GLGizmoCut.cpp:2468–2483,2486–2501,3880–3897` supplies the round manual connector payload: radius (half the displayed size), one-sided depth and tolerances. Use GUI defaults `space=0.3`, `bulge=0.15`. The input is aligned to the cut normal, translated half its authored depth toward that normal and passed as a unit mesh with a size transform (`:3479–3499,4092–4123`). The Web call takes the resulting dimensions, not UI slider inputs.

## Ares scope

Extend the public `PlaterSession.cut(object, instance, z, { snap: { center, radius, depth, radiusTolerance, heightTolerance } })` path. `center` is an already-valid bed XY location, dimensions are finite in millimetres, radius and depth are positive and tolerances are nonnegative. The round profile, default proportions and zero spin are fixed. As with Plug, Snap is an alternative to individual keep/placement options, grouped Cut and other connectors. Use one horizontal cut through one solid and one instance. Keep both pieces on the source plate, with upper Place on Cut and lower Keep Orientation, without arranging.

Route the new option in `crates/ares-wasm/src/plater/transform.rs`; `crates/ares-core/src/plater/cut.rs` and `crates/ares-core/src/project/domain/cut.rs` own dispatch and the live geometry. Reuse the solid split, component placement and region slicer. The result is two objects with ordered volumes `[solid, negative]` and `[solid, solid]`, with `Connector-1` after the unchanged cut solid in each. No separate pin or mesh Boolean. The upper negative does not determine the solid minimum Z.

Defer other shapes or proportions, auto-placement, editing and collision validation, multiple or mixed connectors, other cut frames, grouped Cut, groove and overlap policy. Snap save, reopen and `cut_information.xml` are separate archive-reader/writer behavior, not part of this live cut. Keep existing Dowel and Plug behavior and persistence unchanged.

## Public checks

Use `tests/parity/planar-cut/cut-frustum.3mf` at Z=5 with center `[136.75, 135]`, radius/depth `1.5` mm, and radius/height tolerances `0.25`/`0.5` mm. A pinned `Cut::perform_with_plane` witness yields a closed 722-vertex, 1,440-triangle cylinder above and a closed 130-vertex, 252-triangle split peg below. Compare the public live scene with the Native receipt: membership on plate 1, ordered objects and volume types, the two unchanged solid meshes, component and build matrices, and bounds. Compare curved connector bounds within floating-point precision rather than requiring bit-identical transcendental vertex coordinates across platforms.

For each piece, start a fresh browser session, call Cut, delete the other object and slice plate 1 from the live result. Compare the exact ordered stream to both Native lanes (seed 0 in the seeded lane), using only existing G-code normalization. Slice the same Native-produced witness with the other object skipped by its saved identify ID; do not move either piece. Whole-assembly overlap is not a G-code oracle. The two isolated Native pieces have distinct extrusion from the plain cut controls. The base supports the plain Cut but rejects the Snap option; this should be the first failure, before any Ares Snap slice. Existing planar Cut cases remain unchanged.
