# Cut tool view: colours, contour, connector editing and Dovetail

The cut window draws the scene differently while it is open (`GLGizmoCut.cpp`, 2.5.5). This table records
the original window against the Ares cut branch before the view steps.

| What the window shows | What Ares shows today | Source line |
| --- | --- | --- |
| Every volume is split by the cut plane: above cyan, below magenta, with the volume's own alpha. | The volume keeps its filament colour from the Gouraud `uniformColor`; the plane does not recolour it. | `GLGizmoCut.cpp:82-83,1476-1484`; `gouraud.fs:247` (`dot(world, plane) < 0` = above) |
| A white contour around the section where the plane cuts the object, 0.4 mm wide. | No cut section contour; the section-view cap is only drawn for the section-view tool. | `GLGizmoCut.cpp:586`; `GLGizmosCommon.cpp:328` |
| Connector editing hides the half towards the camera, fills the section dark grey (0.25), keeps the contour, and hides the plane and grabbers. `camera direction · normal < 0.05` hides the upper half, otherwise the lower. | No hidden half, section fill or plane hiding in connector editing. | `GLGizmoCut.cpp:547-566,2589-2600` |
| The plane is grey 0.9 with alpha 0.5 (Dovetail alpha 0.4), light red (1.0, 0.8, 0.8) when the cut cannot run. | The plane overlay is blue (0x4da3ff) with alpha 0.22. | `GLGizmoCut.cpp:97-98,1144` |
| In Dovetail both colours are the plane grey 0.9; the finished halves are drawn as own meshes (upper cyan, lower magenta, modifiers grey 0.75 alpha 0.5) while the originals are hidden. | Dovetail keeps the original volume colour and has no finished-half preview meshes. | `GLGizmoCut.cpp:2203-2245,3359-3376` |

Pictures of the original window (2.5.5): `~/ares-evidence/w40/todo686-cut-tool-1229/cut-view-original/`
(`planar.png`, `planar-below.png`, `dovetail.png` on `tests/parity/cube10.stl`; `connectors-empty.png` and
`connectors-one.png` from the earlier connector run).

Step 6: the core has no Dovetail groove preview: `PlaterSession` exposes only `sectionCaps` (plane cut caps) and cut metrics; it has no API returning the preview halves/tongue geometry for the Dovetail panel, so the Dovetail preview meshes are not drawn.

Performance note: wireframe frame-time measurements were taken with software WebGL (SwiftShader, no GPU): 101,760 triangles moved from 155 ms average (OFF) to 447 ms average (ON); the numbers compare only the two states, not GPU performance.
