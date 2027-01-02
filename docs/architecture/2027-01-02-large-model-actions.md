# Large-model everyday actions (2027-01-02)

Three measurements, all in the release browser build (wasm release profile, worker-side engine time
separate from page time) under Playwright Chromium + SwiftShader on CPUs 48-51:

1. **release engine**: the worker-side engine time of every action (`engine call` column), measured
   by returning the worker's own `performance.now()` duration in the response (temporary probe,
   removed before commit).
2. **browser sphere**: `/home/indexyz/ares-evidence/w30/todo853/sphere-1m.3mf`, one object with
   1,000,000 triangles, one plate (no plate strip thumbnails).
3. **browser thirty objects**: `/home/indexyz/ares-evidence/w30/todo853/thirty-objects.3mf`,
   30 objects x 30,000 triangles on 2 plates (15 objects each).

`today` is from the action start until two animation frames after the action promise resolves.
`engine call` is the sum of worker-side request durations; `main-thread block` is the longest
Long Task while the action runs. The difference is frame wait, structured-clone/message time and
page state work. Before numbers are saved in `/home/indexyz/ares-evidence/w30/todo853/measure-rows.json`.

## Before repairs — browser sphere (1,000,000 triangles)

| Action | today (ms) | engine call (ms) | main-thread block (ms) | where the rest goes | original code |
|---|---:|---:|---:|---|---|
| `move-field` | 901 | 173 | 62 | frame wait / viewport update | GizmoObjectManipulation.cpp:317 change_position_value; Selection matrix only; snapshot UndoRedo.cpp:937-981 |
| `move-field:undo` | 771 | 119 | 59 | frame wait / viewport update | UndoRedo.cpp:1009-1089 load_snapshot; restores shared mesh pointers (Model.hpp:1261), outside set (PartPlate.hpp:746-768) |
| `move-field:redo` | 855 | 120 | 57 | frame wait / viewport update | UndoRedo.cpp:1090-1145 redo; same snapshot load |
| `rotate-field` | 1564 | 191 | 57 | frame wait / viewport update | GizmoObjectManipulation.cpp:380 change_absolute_rotation_value |
| `rotate-field:undo` | 815 | 121 | 61 | frame wait / viewport update | UndoRedo.cpp:1009-1089 load_snapshot; restores shared mesh pointers (Model.hpp:1261), outside set (PartPlate.hpp:746-768) |
| `rotate-field:redo` | 859 | 139 | 60 | frame wait / viewport update | UndoRedo.cpp:1090-1145 redo; same snapshot load |
| `scale-field` | 806 | 72 | 56 | frame wait / viewport update | GizmoObjectManipulation.cpp:408 change_scale_value |
| `scale-field:undo` | 1642 | 117 | 56 | frame wait / viewport update | UndoRedo.cpp:1009-1089 load_snapshot; restores shared mesh pointers (Model.hpp:1261), outside set (PartPlate.hpp:746-768) |
| `scale-field:redo` | 849 | 29 | 59 | frame wait / viewport update | UndoRedo.cpp:1090-1145 redo; same snapshot load |
| `move-handle` | 1527 | 135 | 56 | frame wait / viewport update | GLCanvas3D::do_move / Selection::translate; instance matrix only |
| `move-handle:undo` | 771 | 0 | 0 | frame wait / viewport update | UndoRedo.cpp:1009-1089 load_snapshot; restores shared mesh pointers (Model.hpp:1261), outside set (PartPlate.hpp:746-768) |
| `move-handle:redo` | 142 | 17 | 57 | frame wait / viewport update | UndoRedo.cpp:1090-1145 redo; same snapshot load |
| `rotate-handle` | 801 | 182 | 55 | frame wait / viewport update | GLCanvas3D::do_rotate; instance matrix only |
| `rotate-handle:undo` | 1536 | 118 | 55 | frame wait / viewport update | UndoRedo.cpp:1009-1089 load_snapshot; restores shared mesh pointers (Model.hpp:1261), outside set (PartPlate.hpp:746-768) |
| `rotate-handle:redo` | 822 | 151 | 59 | frame wait / viewport update | UndoRedo.cpp:1090-1145 redo; same snapshot load |
| `scale-handle` | 785 | 42 | 60 | frame wait / viewport update | GLCanvas3D::do_scale; instance matrix only |
| `scale-handle:undo` | 1637 | 119 | 57 | frame wait / viewport update | UndoRedo.cpp:1009-1089 load_snapshot; restores shared mesh pointers (Model.hpp:1261), outside set (PartPlate.hpp:746-768) |
| `scale-handle:redo` | 790 | 29 | 55 | frame wait / viewport update | UndoRedo.cpp:1090-1145 redo; same snapshot load |
| `copy` | 846 | 7 | 0 | frame wait / viewport update | Plater.cpp:22579 copy_selection_to_clipboard; stores shared object/volume handles |
| `paste` | 805 | 90 | 600 | page scene/geometry copy, frame wait | Plater.cpp:22588 paste_from_clipboard; ModelVolume copy shares m_mesh (Model.hpp:1261) |
| `paste:undo` | 2374 | 152 | 1421 | page scene/geometry copy, frame wait | UndoRedo.cpp:1009-1089 load_snapshot; restores shared mesh pointers (Model.hpp:1261), outside set (PartPlate.hpp:746-768) |
| `paste:redo` | 222 | 22 | 111 | page scene/geometry copy, frame wait | UndoRedo.cpp:1090-1145 redo; same snapshot load |
| `clone10` | 2484 | 1017 | 0 | page scene/geometry copy, frame wait | Plater.cpp:22603 clone_selection; shares m_mesh via shared_ptr (Model.cpp:1458) |
| `clone10:undo` | 36975 | 7146 | 15899 | page scene/geometry copy, frame wait | UndoRedo.cpp:1009-1089 load_snapshot; restores shared mesh pointers (Model.hpp:1261), outside set (PartPlate.hpp:746-768) |
| `clone10:redo` | 20753 | 12147 | 561 | page scene/geometry copy, frame wait | UndoRedo.cpp:1090-1145 redo; same snapshot load |
| `delete` | 2459 | 7 | 0 | frame wait / viewport update | Plater.cpp:19344 delete_selected; removes objects, no mesh rewrite |
| `delete:undo` | 4844 | 1634 | 93 | frame wait / viewport update | UndoRedo.cpp:1009-1089 load_snapshot; restores shared mesh pointers (Model.hpp:1261), outside set (PartPlate.hpp:746-768) |
| `delete:redo` | 338 | 2 | 0 | frame wait / viewport update | UndoRedo.cpp:1090-1145 redo; same snapshot load |
| `arrange` | 249 | 181 | 64 | frame wait / viewport update | Plater.cpp:22275 arrange; updates instance matrices only |
| `arrange:undo` | 191 | 18 | 58 | frame wait / viewport update | UndoRedo.cpp:1009-1089 load_snapshot; restores shared mesh pointers (Model.hpp:1261), outside set (PartPlate.hpp:746-768) |
| `arrange:redo` | 2059 | 704 | 57 | frame wait / viewport update | UndoRedo.cpp:1090-1145 redo; same snapshot load |
| `orient` | 4568 | 4284 | 60 | frame wait / viewport update | Plater.cpp:14590 orient; rotates instance matrices |
| `orient:undo` | 1998 | 757 | 59 | frame wait / viewport update | UndoRedo.cpp:1009-1089 load_snapshot; restores shared mesh pointers (Model.hpp:1261), outside set (PartPlate.hpp:746-768) |
| `orient:redo` | 1882 | 658 | 78 | frame wait / viewport update | UndoRedo.cpp:1090-1145 redo; same snapshot load |
| `lay-face` | 2403 | 823 | 57 | frame wait / viewport update | GLCanvas3D lay_on_face; rotates instance matrix |
| `lay-face:undo` | 5126 | 1755 | 58 | frame wait / viewport update | UndoRedo.cpp:1009-1089 load_snapshot; restores shared mesh pointers (Model.hpp:1261), outside set (PartPlate.hpp:746-768) |
| `lay-face:redo` | 1673 | 526 | 61 | frame wait / viewport update | UndoRedo.cpp:1090-1145 redo; same snapshot load |
| `split` | 2762 | 1499 | 0 | frame wait / viewport update | Plater.cpp:22482 split_object; splits volume once |
| `split:undo` | 236 | 109 | 0 | frame wait / viewport update | UndoRedo.cpp:1009-1089 load_snapshot; restores shared mesh pointers (Model.hpp:1261), outside set (PartPlate.hpp:746-768) |
| `split:redo` | 19 | 0 | 0 | frame wait / viewport update | UndoRedo.cpp:1090-1145 redo; same snapshot load |
| `add-part` | 2201 | 159 | 2053 | frame wait / viewport update | GUI_ObjectList.cpp:2645 load_generic_subobject; adds new volume |
| `add-part:undo` | 4632 | 759 | 2247 | frame wait / viewport update | UndoRedo.cpp:1009-1089 load_snapshot; restores shared mesh pointers (Model.hpp:1261), outside set (PartPlate.hpp:746-768) |
| `add-part:redo` | 137 | 12 | 67 | frame wait / viewport update | UndoRedo.cpp:1090-1145 redo; same snapshot load |
| `filament` | 1912 | 575 | 64 | frame wait / viewport update | Tab.cpp / Plater.cpp:13032 set filament slot; no mesh change |
| `filament:undo` | 1668 | 649 | 57 | frame wait / viewport update | UndoRedo.cpp:1009-1089 load_snapshot; restores shared mesh pointers (Model.hpp:1261), outside set (PartPlate.hpp:746-768) |
| `filament:redo` | 2152 | 645 | 57 | frame wait / viewport update | UndoRedo.cpp:1090-1145 redo; same snapshot load |
| `paint-open-color` | 2415 | 1097 | 0 | frame wait / viewport update | GLGizmoPainterBase open; no mesh copy |
| `paint-stroke-color` | 255 | 175 | 75 | page scene/geometry copy, frame wait | GLGizmoMmuSegmentation paint; FacetsAnnotation only |
| `paint-stroke-color:undo` | 1724 | 626 | 70 | page scene/geometry copy, frame wait | UndoRedo.cpp:1009-1089 load_snapshot; restores shared mesh pointers (Model.hpp:1261), outside set (PartPlate.hpp:746-768) |
| `paint-stroke-color:redo` | 1692 | 558 | 72 | page scene/geometry copy, frame wait | UndoRedo.cpp:1090-1145 redo; same snapshot load |
| `paint-close-color` | 2644 | 1013 | 0 | frame wait / viewport update | GLGizmoPainterBase close; no mesh copy |
| `paint-open-support` | 415 | 452 | 0 | frame wait / viewport update | GLGizmoPainterBase open; no mesh copy |
| `paint-stroke-support` | 92 | 11 | 74 | page scene/geometry copy, frame wait | GLGizmoSupport paint; FacetsAnnotation only |
| `paint-close-support` | 2767 | 1123 | 0 | frame wait / viewport update | GLGizmoPainterBase close; no mesh copy |
| `paint-open-seam` | 309 | 301 | 0 | frame wait / viewport update | GLGizmoPainterBase open; no mesh copy |
| `paint-stroke-seam` | 98 | 12 | 78 | page scene/geometry copy, frame wait | GLGizmoSeam paint; FacetsAnnotation only |
| `paint-close-seam` | 2385 | 854 | 0 | frame wait / viewport update | GLGizmoPainterBase close; no mesh copy |
| `paint-open-fuzzy` | 310 | 448 | 0 | frame wait / viewport update | GLGizmoPainterBase open; no mesh copy |
| `paint-stroke-fuzzy` | 104 | 11 | 81 | page scene/geometry copy, frame wait | GLGizmoFuzzySkin paint; FacetsAnnotation only |
| `paint-close-fuzzy` | 3305 | 1285 | 0 | frame wait / viewport update | GLGizmoPainterBase close; no mesh copy |
| `cut` | 3012 | 815 | 0 | page scene/geometry copy, frame wait | GLGizmoCut.cpp:3581 perform_cut; mesh is cut (real geometry change) |
| `cut:undo` | 6077 | 1160 | 3183 | page scene/geometry copy, frame wait | UndoRedo.cpp:1009-1089 load_snapshot; restores shared mesh pointers (Model.hpp:1261), outside set (PartPlate.hpp:746-768) |
| `cut:redo` | 514 | 51 | 113 | page scene/geometry copy, frame wait | UndoRedo.cpp:1090-1145 redo; same snapshot load |

## Before repairs — browser thirty objects (30 x 30,000 triangles)

| Action | today (ms) | engine call (ms) | main-thread block (ms) | where the rest goes | original code |
|---|---:|---:|---:|---|---|
| `move-field` | 4003 | 45 | 3930 | page blocked rendering plate thumbnails (readPixels + toDataURL) | GizmoObjectManipulation.cpp:317 change_position_value; Selection matrix only; snapshot UndoRedo.cpp:937-981 |
| `move-field:undo` | 4007 | 63 | 3721 | page blocked rendering plate thumbnails (readPixels + toDataURL) | UndoRedo.cpp:1009-1089 load_snapshot; restores shared mesh pointers (Model.hpp:1261), outside set (PartPlate.hpp:746-768) |
| `move-field:redo` | 3874 | 229 | 3367 | page blocked rendering plate thumbnails (readPixels + toDataURL) | UndoRedo.cpp:1090-1145 redo; same snapshot load |
| `rotate-field` | 3655 | 205 | 3518 | page blocked rendering plate thumbnails (readPixels + toDataURL) | GizmoObjectManipulation.cpp:380 change_absolute_rotation_value |
| `rotate-field:undo` | 3367 | 60 | 3173 | page blocked rendering plate thumbnails (readPixels + toDataURL) | UndoRedo.cpp:1009-1089 load_snapshot; restores shared mesh pointers (Model.hpp:1261), outside set (PartPlate.hpp:746-768) |
| `rotate-field:redo` | 3759 | 54 | 3450 | page blocked rendering plate thumbnails (readPixels + toDataURL) | UndoRedo.cpp:1090-1145 redo; same snapshot load |
| `scale-field` | 4314 | 225 | 4142 | page blocked rendering plate thumbnails (readPixels + toDataURL) | GizmoObjectManipulation.cpp:408 change_scale_value |
| `scale-field:undo` | 3906 | 58 | 3661 | page blocked rendering plate thumbnails (readPixels + toDataURL) | UndoRedo.cpp:1009-1089 load_snapshot; restores shared mesh pointers (Model.hpp:1261), outside set (PartPlate.hpp:746-768) |
| `scale-field:redo` | 3909 | 222 | 3526 | page blocked rendering plate thumbnails (readPixels + toDataURL) | UndoRedo.cpp:1090-1145 redo; same snapshot load |
| `move-handle` | 4695 | 213 | 4572 | page blocked rendering plate thumbnails (readPixels + toDataURL) | GLCanvas3D::do_move / Selection::translate; instance matrix only |
| `move-handle:undo` | 1479 | 658 | 0 | frame wait / viewport update | UndoRedo.cpp:1009-1089 load_snapshot; restores shared mesh pointers (Model.hpp:1261), outside set (PartPlate.hpp:746-768) |
| `move-handle:redo` | 2087 | 57 | 1841 | page blocked rendering plate thumbnails (readPixels + toDataURL) | UndoRedo.cpp:1090-1145 redo; same snapshot load |
| `rotate-handle` | 4129 | 38 | 4076 | page blocked rendering plate thumbnails (readPixels + toDataURL) | GLCanvas3D::do_rotate; instance matrix only |
| `rotate-handle:undo` | 2614 | 56 | 2459 | page blocked rendering plate thumbnails (readPixels + toDataURL) | UndoRedo.cpp:1009-1089 load_snapshot; restores shared mesh pointers (Model.hpp:1261), outside set (PartPlate.hpp:746-768) |
| `rotate-handle:redo` | 3558 | 61 | 3344 | page blocked rendering plate thumbnails (readPixels + toDataURL) | UndoRedo.cpp:1090-1145 redo; same snapshot load |
| `scale-handle` | 4294 | 222 | 4112 | page blocked rendering plate thumbnails (readPixels + toDataURL) | GLCanvas3D::do_scale; instance matrix only |
| `scale-handle:undo` | 4705 | 562 | 3239 | page blocked rendering plate thumbnails (readPixels + toDataURL) | UndoRedo.cpp:1009-1089 load_snapshot; restores shared mesh pointers (Model.hpp:1261), outside set (PartPlate.hpp:746-768) |
| `scale-handle:redo` | 2784 | 226 | 2487 | page blocked rendering plate thumbnails (readPixels + toDataURL) | UndoRedo.cpp:1090-1145 redo; same snapshot load |
| `copy` | 1355 | 726 | 0 | frame wait / viewport update | Plater.cpp:22579 copy_selection_to_clipboard; stores shared object/volume handles |
| `paste` | 2598 | 135 | 2452 | page blocked rendering plate thumbnails (readPixels + toDataURL) | Plater.cpp:22588 paste_from_clipboard; ModelVolume copy shares m_mesh (Model.hpp:1261) |
| `paste:undo` | 3144 | 57 | 2795 | page blocked rendering plate thumbnails (readPixels + toDataURL) | UndoRedo.cpp:1009-1089 load_snapshot; restores shared mesh pointers (Model.hpp:1261), outside set (PartPlate.hpp:746-768) |
| `paste:redo` | 3610 | 401 | 2954 | page blocked rendering plate thumbnails (readPixels + toDataURL) | UndoRedo.cpp:1090-1145 redo; same snapshot load |
| `clone10` | 4538 | 822 | 3693 | page blocked rendering plate thumbnails (readPixels + toDataURL) | Plater.cpp:22603 clone_selection; shares m_mesh via shared_ptr (Model.cpp:1458) |
| `clone10:undo` | 5798 | 62 | 5726 | page blocked rendering plate thumbnails (readPixels + toDataURL) | UndoRedo.cpp:1009-1089 load_snapshot; restores shared mesh pointers (Model.hpp:1261), outside set (PartPlate.hpp:746-768) |
| `clone10:redo` | 5029 | 92 | 4508 | page blocked rendering plate thumbnails (readPixels + toDataURL) | UndoRedo.cpp:1090-1145 redo; same snapshot load |
| `delete` | 3844 | 34 | 3785 | page blocked rendering plate thumbnails (readPixels + toDataURL) | Plater.cpp:19344 delete_selected; removes objects, no mesh rewrite |
| `delete:undo` | 4026 | 241 | 3571 | page blocked rendering plate thumbnails (readPixels + toDataURL) | UndoRedo.cpp:1009-1089 load_snapshot; restores shared mesh pointers (Model.hpp:1261), outside set (PartPlate.hpp:746-768) |
| `delete:redo` | 3172 | 58 | 2772 | page blocked rendering plate thumbnails (readPixels + toDataURL) | UndoRedo.cpp:1090-1145 redo; same snapshot load |
| `arrange` | 5177 | 2814 | 2433 | page blocked rendering plate thumbnails (readPixels + toDataURL) | Plater.cpp:22275 arrange; updates instance matrices only |
| `arrange:undo` | 4425 | 58 | 4070 | page blocked rendering plate thumbnails (readPixels + toDataURL) | UndoRedo.cpp:1009-1089 load_snapshot; restores shared mesh pointers (Model.hpp:1261), outside set (PartPlate.hpp:746-768) |
| `arrange:redo` | 2611 | 224 | 2246 | page blocked rendering plate thumbnails (readPixels + toDataURL) | UndoRedo.cpp:1090-1145 redo; same snapshot load |
| `orient` | 4688 | 494 | 4225 | page blocked rendering plate thumbnails (readPixels + toDataURL) | Plater.cpp:14590 orient; rotates instance matrices |
| `orient:undo` | 2871 | 66 | 2656 | page blocked rendering plate thumbnails (readPixels + toDataURL) | UndoRedo.cpp:1009-1089 load_snapshot; restores shared mesh pointers (Model.hpp:1261), outside set (PartPlate.hpp:746-768) |
| `orient:redo` | 3050 | 65 | 2811 | page blocked rendering plate thumbnails (readPixels + toDataURL) | UndoRedo.cpp:1090-1145 redo; same snapshot load |
| `lay-face` | 4284 | 193 | 4095 | page blocked rendering plate thumbnails (readPixels + toDataURL) | GLCanvas3D lay_on_face; rotates instance matrix |
| `lay-face:undo` | 3857 | 58 | 3594 | page blocked rendering plate thumbnails (readPixels + toDataURL) | UndoRedo.cpp:1009-1089 load_snapshot; restores shared mesh pointers (Model.hpp:1261), outside set (PartPlate.hpp:746-768) |
| `lay-face:redo` | 2745 | 315 | 2305 | page blocked rendering plate thumbnails (readPixels + toDataURL) | UndoRedo.cpp:1090-1145 redo; same snapshot load |
| `split` | 179 | 176 | 0 | frame wait / viewport update | Plater.cpp:22482 split_object; splits volume once |
| `split:undo` | 222 | 0 | 0 | frame wait / viewport update | UndoRedo.cpp:1009-1089 load_snapshot; restores shared mesh pointers (Model.hpp:1261), outside set (PartPlate.hpp:746-768) |
| `split:redo` | 10 | 0 | 0 | frame wait / viewport update | UndoRedo.cpp:1090-1145 redo; same snapshot load |
| `add-part` | 2699 | 83 | 2593 | page blocked rendering plate thumbnails (readPixels + toDataURL) | GUI_ObjectList.cpp:2645 load_generic_subobject; adds new volume |
| `add-part:undo` | 2134 | 44 | 1884 | page blocked rendering plate thumbnails (readPixels + toDataURL) | UndoRedo.cpp:1009-1089 load_snapshot; restores shared mesh pointers (Model.hpp:1261), outside set (PartPlate.hpp:746-768) |
| `add-part:redo` | 1289 | 169 | 977 | frame wait / viewport update | UndoRedo.cpp:1090-1145 redo; same snapshot load |
| `filament` | 2870 | 30 | 2827 | page blocked rendering plate thumbnails (readPixels + toDataURL) | Tab.cpp / Plater.cpp:13032 set filament slot; no mesh change |
| `filament:undo` | 3012 | 48 | 2756 | page blocked rendering plate thumbnails (readPixels + toDataURL) | UndoRedo.cpp:1009-1089 load_snapshot; restores shared mesh pointers (Model.hpp:1261), outside set (PartPlate.hpp:746-768) |
| `filament:redo` | 2681 | 174 | 2419 | page blocked rendering plate thumbnails (readPixels + toDataURL) | UndoRedo.cpp:1090-1145 redo; same snapshot load |
| `paint-open-color` | 1492 | 534 | 0 | frame wait / viewport update | GLGizmoPainterBase open; no mesh copy |
| `paint-stroke-color` | 2224 | 59 | 2156 | page blocked rendering plate thumbnails (readPixels + toDataURL) | GLGizmoMmuSegmentation paint; FacetsAnnotation only |
| `paint-stroke-color:undo` | 2698 | 304 | 1947 | page blocked rendering plate thumbnails (readPixels + toDataURL) | UndoRedo.cpp:1009-1089 load_snapshot; restores shared mesh pointers (Model.hpp:1261), outside set (PartPlate.hpp:746-768) |
| `paint-stroke-color:redo` | 1892 | 59 | 1734 | page blocked rendering plate thumbnails (readPixels + toDataURL) | UndoRedo.cpp:1090-1145 redo; same snapshot load |
| `paint-close-color` | 488 | 150 | 0 | frame wait / viewport update | GLGizmoPainterBase close; no mesh copy |
| `paint-open-support` | 42 | 31 | 0 | frame wait / viewport update | GLGizmoPainterBase open; no mesh copy |
| `paint-stroke-support` | 1636 | 55 | 1574 | page blocked rendering plate thumbnails (readPixels + toDataURL) | GLGizmoSupport paint; FacetsAnnotation only |
| `paint-close-support` | 572 | 153 | 0 | frame wait / viewport update | GLGizmoPainterBase close; no mesh copy |
| `paint-open-seam` | 599 | 310 | 0 | frame wait / viewport update | GLGizmoPainterBase open; no mesh copy |
| `paint-stroke-seam` | 1086 | 57 | 1022 | page blocked rendering plate thumbnails (readPixels + toDataURL) | GLGizmoSeam paint; FacetsAnnotation only |
| `paint-close-seam` | 529 | 148 | 0 | frame wait / viewport update | GLGizmoPainterBase close; no mesh copy |
| `paint-open-fuzzy` | 45 | 37 | 0 | frame wait / viewport update | GLGizmoPainterBase open; no mesh copy |
| `paint-stroke-fuzzy` | 1711 | 47 | 1657 | page blocked rendering plate thumbnails (readPixels + toDataURL) | GLGizmoFuzzySkin paint; FacetsAnnotation only |
| `paint-close-fuzzy` | 1247 | 397 | 0 | frame wait / viewport update | GLGizmoPainterBase close; no mesh copy |
| `cut` | 2471 | 281 | 2241 | page blocked rendering plate thumbnails (readPixels + toDataURL) | GLGizmoCut.cpp:3581 perform_cut; mesh is cut (real geometry change) |
| `cut:undo` | 2455 | 42 | 2274 | page blocked rendering plate thumbnails (readPixels + toDataURL) | UndoRedo.cpp:1009-1089 load_snapshot; restores shared mesh pointers (Model.hpp:1261), outside set (PartPlate.hpp:746-768) |
| `cut:redo` | 1128 | 60 | 946 | page scene/geometry copy, frame wait | UndoRedo.cpp:1090-1145 redo; same snapshot load |
| `plate-next` | 3287 | 24 | 1628 | frame wait / viewport update | PartPlate.cpp:6997 select_plate; no mesh change |
| `plate-first` | 3446 | 25 | 1867 | frame wait / viewport update | PartPlate.cpp:6997 select_plate; no mesh change |

## Where the time actually went

A CPU profile of one `move-field` on the thirty-object project (8,528 ms total) showed:

| self time | function |
|---:|---|
| 7,242 ms | `readPixels` (WebGL render target readback in `plateThumbnails`) |
| 1,176 ms | `toDataURL` (PNG encode of each plate thumbnail) |
| 353 ms | wasm/JS module program work |
| < 5 ms each | everything else (matrix update, React, worker message) |

`ViewportView` recomputed **all** plate thumbnails in a `useEffect` keyed on the whole `scene`
object, `selection`, `loaded`, `currentPlate` and `theme`, on the Prepare canvas too, although
the Preview plate strip is the only consumer. The original only invalidates the affected plate's
`thumbnail_data` (`PartPlate.cpp:7371-7412`) and renders the plate switcher when it is drawn
(`GLCanvas3D.cpp:10998-11020`, `Plater.cpp:18420-18430`). Every Prepare edit on a 2-plate project
therefore spent 3.5-8 s rendering 192x192 MSAA plate thumbnails synchronously, hiding the real
engine cost (30-220 ms).

The second profile, with the thumbnail work removed from Prepare, was 75 ms for the same
`move-field` (was 4,003 ms in the table above; 8,528 ms in the profile run).

## Repairs

1. **Prepare no longer renders Preview plate thumbnails.** The effect now runs only for the
   non-editable Preview viewport while its tab is shown (`web/app/src/viewport/ViewportView.tsx`).
   When Preview is shown the strip is still computed from the current scene before it is painted;
   Prepare actions do no thumbnail readback. Before: thirty `move-field` 4,003 ms, profile 8,528 ms
   (7,242 ms readPixels + 1,176 ms toDataURL). After: 75 ms profile and 0 readPixels/0 toDataURL
   during the Prepare edit in the new `largeModelActions.spec.ts` (13.7 s, passed; red proof with
   the old condition: the same spec failed with `readPixels: 8`, `toDataURL: 8`, expected 0/0).
   The zero check is a plain `expect` after the edit's viewport has no `data-drawing`; the Preview
   proof is four visible plate pictures, not call counts. Switching to
   Preview still renders the two 192x192 plate thumbnails (11.1 s on the thirty-object project
   under SwiftShader); that is the same render the original does on switch (`Plater.cpp:12823`,
   `GLCanvas3D.cpp:10998-11020`).
2. **Snapshot restore no longer rechecks outside flags when the bed did not change.**
   `PartPlateList` serializes `instance_outside_set` (`PartPlate.hpp:746-768`) and the original
   `rebuild_plates_after_deserialize` restores it without calling `check_outside`
   (`PartPlate.cpp:8370-8392`). `PlaterSession::load_snapshot` called `recheck_outside` over every
   instance, recomputing 2D hulls from all vertices on each undo/redo. It now rechecks only if the
   bed shape/size/height/mode differs from the snapshot (`crates/ares-core/src/plater/snapshot.rs`,
   `plate_list.rs`). Direct engine call: `loadSnapshot` of an 11-object session sharing one
   1M-triangle mesh is 3.0 ms after the fix (before row `clone10:undo` spent 7,146 ms of engine
   time sum and 36,975 ms total in the browser run).
3. **Shared meshes are packed once in a scene.** Clones and pasted volumes share
   `Arc<MeshGeometry>` (the `shared_ptr<const TriangleMesh>` of `Model.hpp:1261`, `Model.cpp:1458`)
   but `pack_project_scene` copied the same vertices/indices for every volume, so `plater.scene()`
   after paste/clone10 serialized 2-11 copies of the 1M-triangle mesh. It now reuses the first
   offsets for identical geometry pointers (`crates/ares-wasm/src/scene.rs`). Direct measurement:
   sphere starts at 500,002 vertices / 1 object; after `cloneObjects(10)`, 11 objects still pack
   500,002 vertices (before: 11 x 500,002 = 5,500,022); `plater.scene()` 29.4 ms (before row
   `clone10`: max engine call 756 ms, scene response ~1,017 ms sum); clone call 870 ms on the
   loaded host. Capacity now counts each shared mesh once: before this commit, wasm memory
   `memory.buffer.byteLength` after clone10 was 337,248,256 bytes and after `plater.scene()`
   469,303,296 bytes (+132,055,040); after this commit both are 337,248,256 bytes (+0 bytes)
   and `plater.scene()` is 23.8 ms (was 35.5 ms in the same setup).

## Point 5: outside flag refresh on move (2027-01-02)

Native release test (`cargo test --release -p ares-core --lib measure_move_outside_parts -- --nocapture`,
temporary test removed after measuring), one move of the 1,000,000-triangle sphere and one move of
20 selected cubes from `thirty-objects.3mf`:

| part | sphere before | sphere after | 20 cubes before | 20 cubes after |
|---|---:|---:|---:|---:|
| `DynamicPrintConfig::new` per edit | 0.594 ms | 0.617 ms | 0.777 ms × 20 keys | 0.769 ms × 1 |
| `imex_zones` per edit | 0.011 ms | 0.028 ms | 0.014 ms × 20 keys | 0.014 ms × 1 |
| `instance_bounding_box` for keys | 1.200 ms | 1.385 ms | 0.039 ms | 0.046 ms |
| `convex_hull_3d` first touch on move | 758.556 ms | 0 (computed at load) | 113.647 ms | 0 (computed at load) |
| `convex_hull_2d` first projection | 5.558 ms | 6.259 ms | 14.758 ms | 0.958 ms |
| `translate_instances` total | 3.255 ms | 3.016 ms | 16.336 ms | 3.907 ms |

The first hull was not a lost cache: the 3MF loader never computed it (`ModelVolume` constructs
its convex hull eagerly, `Model.hpp:1218-1225`); Ares computed it on the first outside check.
`project/load/mesh_prepare.rs` now computes it at load, and `MeshGeometry` caches the projected
2D hull per linear transform (`ModelVolume::m_cached_2d_polygon`, `Model.cpp:2831-2906`), so
translation moves reuse the 2D polygon. Config and zones are built once per edit in
`PlateList::refresh_instances_outside` for all moved keys; `notify_instance_update` now returns
the error instead of discarding it, and the plate-only part is batched in transforms and finish
steps.

## List carried forward (not changed in this step)

- W25 one-pass reader merge (row 14): replace the loader thread-local `with_load_cancel` /
  `load_canceled` by a parameter of the reader and delete the thread-local.
- W8 row 15 (`autoBackup` / one-pass reader): auto-backup was not present at the base
  (`web/app/src/state/autoBackup.ts` absent at `eefeceb5ff` and in `origin/w8/batch10f-assemble-0101`
  at `5c22a84561`); measure and repair the backup row after row 15 lands (ARD 0145; original
  writes only changed objects, `Plater.cpp:16670-16700`).
- Held-reply structural edit: snapshot taken before the reply of paste/add part holds the page's
  old scene; loading it later can find no object in `applyLayoutState` (`objects.find(...)!`).
  Checked with `web/e2e/replyHold.ts`: holding `platerScene` after paste and running `move-field`
  threw `TypeError: Cannot read properties of undefined (reading 'volumes')` in
  `applyLayoutState` (25 s check, reproduced with a 4-plate fixture).
- Rows not completed: Save Project / export STL (the 3MF export captures four 512x512
  `platePictures` views per plate in `captureExportPlatePictures`; this is GPU/readback bound on
  SwiftShader) and automatic backup (W8 row 15 not in `origin/w8/batch10f-assemble-0101` at
  `5c22a84561`; `state/autoBackup.ts` absent). Prepare/Preview switch on the thirty-object project
  after this repair is 11.1 s, dominated by the two Preview plate thumbnails described above.

## Mapping to the original

All original line references in the tables use `~/ares-coord/orca-source-255/src`. The original
shares meshes between `ModelVolume`s (`Model.hpp:1261`, `Model.cpp:1458`), keeps undo snapshots as
object/mesh histories with pointer dedup (`UndoRedo.cpp:843-866`, `:937-981`), stores
`instance_outside_set` in the plate snapshot (`PartPlate.hpp:746-768`), and renders plate thumbnails
only from the plate switcher (`GLCanvas3D.cpp:10998-11020`).
