# Prime tower in Prepare (TODO 766) — behaviour table

Source: OrcaSlicer 2.5.5 `~/ares-coord/orca-source-255`.

| Behaviour | Source | Ares today |
|---|---|---|
| Show tower when enabled, with smooth timelapse / wrapping / multi-colour, not belt, by-object only with one instance, no tower without objects, depth 0 none | `GLCanvas3D.cpp:3636-3735` | `scene.wipeTower` is only read by `viewerProbe.ts`; Prepare draws nothing |
| Preview body before slicing: box/rib outline + brim slab | `3DScene.cpp:988-1053` | none |
| Real mesh after slicing | `3DScene.cpp:1055-1095` | none |
| Colours and transparency | `3DScene.cpp:838-880,1120 ff.` | none |
| Outside-bed highlight | `3DScene.cpp:1408-1440`, `GLCanvas3D.cpp:3789-3792` | notices only in `state/platesNotices.ts` |
| Selecting the tower, clearance while dragging, no context menu, move writes `wipe_tower_x/y` of that plate only | `Selection.cpp`, `GLCanvas3D.cpp:5077,5348,5550,5599,5788-5905` | none |
| Gizmo bar, arrow keys, Delete, Ctrl+A, object list when selected | source grep pending | none |

Open questions: native-window screenshots for rectangle/cone/rib before/after slice, selected, dragged are not captured yet; gizmo-bar/keyboard behaviour still to be extracted from source.
