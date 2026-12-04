# Planar Cut: ordered mesh coordinates for a round Snap

Base: `980939a6489a50aacb49724e9516e90f7ae0bceb`. OrcaSlicer pin: `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

## Upstream boundary

- `src/libslic3r/TriangleMesh.cpp:936–966` computes the cylinder's angular step in double, multiplies it by the ring index in double, then narrows to the `float` angle of `Eigen::Rotation2Df`. Rotating `(0, 1)` gives `(-sin(angle), cos(angle))`. `src/libslic3r/CutUtils.cpp:100–128` uses this unit cylinder for the round Snap's upper negative hole.
- `TriangleMesh.cpp:1237–1272,1287–1334` computes the Snap arcs, bulge radius, and accumulated jaw angles in float. Rotations of the base, bulge, and tip vectors use `Eigen::Rotation2Df`; the tip Y is `cos(tip_angle) * 0.5f`. `CutUtils.cpp:130–136` copies the jaw mesh to the lower solid member. `src/libslic3r/Model.cpp:1402–1429,2793–2808` centers newly created meshes but does not recenter a copy. Placement and hole tolerance adjust transforms, not the rotated vertex coordinates.
- With the same finite binary32 angles, the platform trig used by Ares can round differently from the pinned Native float trig. The first upper difference is ring sector 13 (vertex 28 X) at `-sin(angle)`. The first lower difference is jaw 0, sector 6 tip (vertex 22 Y) at `cos(tip_angle) * 0.5f`. Both differ by one ULP before placement. The tested defaults use valid inverse-cosine arguments and terminate normally; triangle order and indices already match.

## Ares scope

In `crates/ares-core/src/project/domain/cut/connector.rs` and `crates/ares-core/src/project/domain/cut/snap.rs`, use the existing `crate::scalar_math::sincosf::sin_cos` for the default round Snap cylinder and jaw rotations. It ports the float trig used by the pinned reference and is already used by `crates/ares-core/src/fill/tpms_fk.rs`. Keep the incoming angles, the double-to-float narrowing for the cylinder, the float jaw angle accumulation, the bulge formula, and all subsequent operations as they are. Use the existing mesh construction and ordering. The square Plug and Dowel paths keep their current behavior.

No change to connector dimensions, layout, centering, component or build transforms, part types, triangle indices or winding, or 3MF save/reopen/resave. Do not add a target-dependent fallback, a per-angle value table, or a tolerance to the comparator. Other connector profiles or proportions, generalized mesh or trig changes, and Native builds with a different math library are out of scope.

## Public checks

Use the pinned Cut probe for the stock `cut-frustum.3mf` box and a closed four-face tetrahedron with the same embedded presets and placement. For each, cut at bed Z `5` using one default round Snap at XY `[136.75, 135]`, radius/depth `1.5` mm, radius/height tolerances `0.25`/`0.5` mm. The public browser `PlaterSession.cut` and `scene` expose the live Ares WASM mesh. Compare all ordered local vertex `f32` bits and triangle indices to the pinned Native-generated mesh; ensure the probe's archive reproduces its live mesh hash. Require unchanged part kinds, build/component transforms, and membership. The comparison is before Ares Save and does not normalize, reorder, or round the coordinates. Confirm the Rust host and browser WASM expose the same ordered mesh bytes against the same Native reference.

Check the no-connector cuts of both inputs and keep the existing Plug, Dowel, live Snap slicing and Snap persistence cases unchanged. Both the official and seeded Native lanes must retain the existing paired controls, including exact ordered isolated stock Snap G-code with the existing generator normalization. On the base the stock and tetrahedron vertex comparisons fail at runtime after Cut, not in oracle setup; after the change both match Native exactly.
