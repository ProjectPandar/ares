# Tilt a centered Dovetail cut about X

OrcaSlicer `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19` routes the X rotation grabber through `dragging_grabber_rotation` (`src/slic3r/GUI/Gizmos/GLGizmoCut.cpp:1765–1805,1828–1842`). The gizmo supports continuous rotation as well as coarse and fine snaps. Accept any proper orthonormal frame representing a rotation about X, including negative angles, in addition to the existing Z-yaw frames. Keep the selected-solid XY center constraint. See the [Dovetail yaw spec](2026-12-08-cut-dovetail-yaw.md) for the existing one-groove output contract.

Use the full frame for the four selected-solid admission lines and for the local X and Z offsets and rotations of the shoulder, flap, and trim cuts (`src/libslic3r/CutUtils.cpp:634–647,685–731`). Preserve upper Place on Cut and lower Keep Orientation. Apply the inverse extracted cut rotation to the upper instance before folding the merged volume's center into its instance transform. Drop each result using its lowest rotated point. Keep the source plate, output order, names, and shared cut identity (checksum 2, zero connectors).

On `cut-frustum.3mf` with center `[135.5,136,5]` mm, use the measured initial depth/width `1/4` mm at inverse zoom `1/16`, flap/groove angle `60°/0°`, and depth/width tolerances `0.1/0.1` mm. Identity and X +15° and +45° all passed Native admission, authored, reopened, and sliced in the official and seeded lanes. Both tilt witnesses changed both complete normalized member streams relative to identity. For each witness, check exact live and reopened indexed meshes, placement and cut metadata, and complete normalized G-code against Native after aligned archive round trips. Replay Native-authored tilt archives as controls; rejected off-center and deferred Y frames must leave the scene and saved archive unchanged.

## Separate Y +15° replay gap

Native also admits centered Y +15°, but replay of its upper Native-authored member in Ares `5d10183e69` changes the `EXCLUDE_OBJECT_DEFINE` polygon vertex `[133.289,129.875]` to `[134.16,129.838]` in both lanes. The rest of the normalized stream matches. Both engines slice an archive authored by Native.
