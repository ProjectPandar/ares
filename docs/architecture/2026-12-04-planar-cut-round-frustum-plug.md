# Planar Cut with a round frustum Plug

This extends [round prismatic Plug parity](2026-12-04-planar-cut-round-plug.md) at Ares `a7bba88adb49065ed06de208ae6789e9520e4b16`, targeting OrcaSlicer `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

## Connector mesh and placement

`src/slic3r/GUI/Gizmos/GLGizmoCut.cpp:4070–4101` selects 360 sectors for Circle and calls `its_make_frustum(1.0, 1.0, 2 * PI / 360)` for a Frustum Plug. The geometry comes from `src/libslic3r/TriangleMesh.cpp:978–1021`: the angular step is double precision and each ring uses float rotations, with unit radius at the bottom and half-unit radius at the top. Its two cap centers and 360 paired ring points give 722 vertices and 1,440 triangles, in the same order as the Prism cylinder. `src/libslic3r/Model.cpp:1402–1429,2793–2808` centers the mesh on volume creation and preserves it when copying the volume.

Ares combines the existing Circle sector count with the existing Frustum top radius in the shared radial mesh constructor, retaining the pinned scalar float rotations. The same mesh supplies both sides. `src/libslic3r/CutUtils.cpp:100–136` copies the Plug into an upper negative volume and a lower model part; `:28–57` applies tolerances and 0.05 mm overlap only to the upper copy. This change preserves the existing one-sided transforms, placement, Plug archive metadata and volume types.

## Public Cut boundary

`PlaterSession.cut` accepts `{ plug: { shape: "circle", style: "frustum", ...dimensions } }` for one zero-spin Plug on a horizontal plane through one solid and one instance. Shape remains required. The existing Circle/Prism, Square/Prism, Square/Frustum and no-connector requests keep their meaning. Other shapes, Dowel and Snap variants, multiple connectors and interactive authoring are outside this change.

## Public checks

Cut `tests/parity/planar-cut/cut-frustum.3mf` at bed Z 5 mm with center `[136.75, 135]`, radius and depth 1.5 mm, radial and height tolerances 0.25 and 0.5 mm, upper Place on Cut and lower Keep Orientation. Compare live ordered mesh hashes, transforms, volume types and plate membership to pinned Native. Check each isolated round-frustum member against both the official and seeded Native plate 1 G-code streams. Run Square/Frustum, Circle/Prism, and no connector as controls. Before the change, Native produces both round-frustum references but the live public Cut rejects the Circle/Frustum pair before generating either member.
