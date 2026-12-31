# Object menu: Subdivision mesh (Lost color)

## Source table

| Entry | Source line | Tooltip | Enable rule | Effect |
| --- | --- | --- | --- | --- |
| `Subdivision mesh (Lost color)` in the object/part menu's Modify group | `GUI_Factories.cpp:1393-1429` (`append_menu_item_modify`, `if (is_mesh)`, `if (!multi_selection)` calls `append_menu_item_smooth_mesh`), `:2410-2416` (`append_menu_item_smooth_mesh`), object menu `:1784`, part menu `:1893` | none (`""`) | `Plater::can_smooth_mesh` (`Plater.cpp:15133-15147`): for an object selection every selected object's `get_object_stl_stats().open_edges == 0`; for a part selection the parent object's `open_edges == 0` (the source checks the object stats, not the part stats); multi-selection is not offered (`!multi_selection`) | `ObjectList::smooth_mesh` (`GUI_ObjectList.cpp:6608-6705`): snapshot `smooth_mesh`; when whole object (no part selected) every volume of the object, when parts are selected only those volumes, gets `TriangleMeshDeal::smooth_triangle_mesh` (`TriangleMeshDeal.cpp:14-36`) = one `igl::loop` subdivision (`deps_src/libigl/igl/loop.cpp:21-126`): every triangle becomes four, old vertices move by the boundary `1/8, 1/8, 3/4` or interior Loop weights, each edge gets a midpoint/`3/8, 3/8, 1/8, 1/8` vertex (boundary midpoint `1/2, 1/2`); if `facets_count() * 4 > 1_000_000` a Yes/No warning asks `Object "name" will exceed 1 million faces after this subdivision, which may increase slicing time. Do you want to continue?` (or `Part "name" ...`); if a volume's `ok` is false the first error dialog says `"name" part's mesh contains errors. Please repair it first.`; when `keep_painting` app config is on the volume saves painting before `set_mesh` and restores it after the new mesh, otherwise `restore_painting(nullopt)` clears that processed volume's painting; non-model/empty volumes save none; `set_new_unique_id`, convex hull invalidated, object `invalidate_bounding_box`/`ensure_on_bed`, `Plater::changed_mesh` marks the object edited; the object's bounding box, plates and saved 3MF metadata (`source_*`, matrix, cut information) stay |

A part selection processes only the selected parts; other parts and their painting are untouched (the original
clears painting only through each processed volume's `restore_painting(nullopt)`). A cut object is not
excluded: it is smoothed like any object and its `cut_information.xml` / `is_cut()` identity stays.

## Ares port

- `crates/ares-core/src/geometry/loop_subdivision.rs` is a function-for-function port of
  `TriangleMeshDeal::smooth_triangle_mesh` and `igl::loop` (MPL-2.0, loop.cpp/adjacency_list.cpp/
  triangle_triangle_adjacency.cpp), including loop order and float accumulation order.
- `evidence/probe: tools/chain-probe/smooth-mesh.cpp` + `.nix` calls the original
  `TriangleMeshDeal::smooth_triangle_mesh`; fixtures cube, icosahedron sphere, open icosahedron and two
  tetrahedra sharing an edge (non-manifold edge). The original aborts on some more arbitrary non-manifold
  fans; Ares treats invalid/topology-overrun input as the intended `ok = false` error instead of
  reproducing the C++ heap corruption. An unused vertex is copied unchanged (the original leaves it NaN).
- `PlaterSession::smooth_mesh(object, volume, keep_painting)` (`plater/smooth_mesh.rs`) ports
  `ObjectList::smooth_mesh`: whole object (every volume) or one part; per-volume save/restore painting;
  `replace_mesh` + `ensure_on_bed`; clears pending paint edits, marks the object for slicing; returns the
  first error-notice text if a volume fails. `smooth_mesh_error_notice` carries the original error text;
  the page's `smoothMesh.ts` owns the 1 million face question text and limit.
- WASM exposes `smoothMesh(object, volume, keepPainting)` and keeps the probe probe-free; the page entry
  sits beside `Simplify Model` (before `Fix Model`) for a single object or part, disabled by
  `object.openEdges > 0`, opens the original Yes/No warning above 1 million resulting faces and takes one
  undo snapshot named `smooth_mesh`.
