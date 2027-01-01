# Opening large models: stage measurements (0.1.122)

Date: 2027-01-01. Branch `w25/todo806-open-large-0101` from
`origin/coord/line-0.1.122` (`177ef17c45`). Measurement only; no product code is changed by
this document.

## Method

- Release engine: `wasm-release` (`cargo build -p ares-wasm --target wasm32-unknown-unknown
  --profile wasm-release`) and the production web build of 0.1.122.
- Browser: Playwright headless Chromium with SwiftShader, viewport 1600×900, CPUs 32-35,
  one worker. Three cold opens per file after a page reload; table values are the median.
  Temporary `performance.mark`/`measure` points and a worker `BroadcastChannel` timing feed
  were used; they are not committed. `?probes=0` disables the viewer-probe mesh digest, which
  otherwise hashes all position/index bytes in JS on every render.
- Native core route: a throw-away release example (`w25_open_bench`, deleted before the
  document commit) calling `ares_core::read_model_file` / `finish_model_file` /
  `ares_wasm::load_scene` for STL and `ares_core::load_project` / `ares_wasm::load_scene`
  for 3MF, three runs median, CPUs 32-35.
- Profile: `perf record -e cycles:u -F 299 -g --call-graph dwarf --user-callchains` on an
  unstripped release example (`perf_event_paranoid = 2` rejects kernel callchains).
- Original: OrcaSlicer 2.5.5 window in the isolated Xvfb probe (display `:170`, CPUs 32-35);
  timestamps read from Orca's debug log `datadir/log/debug_*.log.0` (`log/app.log` in the
  run folder holds only GTK diagnostics). STL: `load_files: normal_paths` →
  `load_files:10088, finished load_model_objects` (`3406 ms`). 3MF: `load_files: normal_paths`
  → last load/UI line `update_slice_print_status` after `load_files:9418` (`6663 ms`; this
  production-extension 3MF has no `load_project done` line).

Files are in `~/ares-evidence/w25/todo806/`:

| file | triangles | vertices | on-disk | notes |
|---|---:|---:|---:|---|
| `sphere-100k.stl` | 100,000 | 50,002 | 4.8 MB | binary STL, closed bumpy UV sphere |
| `sphere-300k.stl` | 300,000 | 150,002 | 15.0 MB | same generator |
| `sphere-1m.stl` | 1,000,000 | 500,002 | 50.0 MB | same generator |
| `sphere-100k.3mf` | 100,000 | 50,002 | 0.9 MB | saved by `ares --export-3mf` from the STL (external object model) |
| `sphere-300k.3mf` | 300,000 | 150,002 | 2.7 MB | saved by `ares --export-3mf` |
| `sphere-1m.3mf` | 1,000,000 | 500,002 | 8.8 MB | saved by `ares --export-3mf` |
| `w25-1m.3mf` | 1,000,000 | 500,002 | 7.2 MB | supplied cylinder, inline 3D model; cap centres have valence 250,000 |

`gen_spheres.py` is the closed bumpy-sphere generator (segments × rings = 250×200, 500×300,
1000×500; `2 * segments * rings` triangles).

## Browser release timings (ms, median of 3)

`Read input` is `File.arrayBuffer()`. `Core import/parse` is `geometryFileRead` (STL
parse/repair) or `importThreeMf` (unzip + XML + mesh preparation + session). `Session
create/add` is the empty plater session, empty scene, `prepareGeometryFiles` and
`addGeometryFiles` (STL only). `Scene JSON + buffers` is the final `platerScene`
(metadata JSON + positions/indices, including worker→page transfer). `Page commit + first
draw` is the time from `state-set` to the first model draw (3MF) or the arrange-settings
commit window that contains the first draw (STL). `Box/hull` is `platerObjectInfo`.
`Ready` is the `Ready to slice` status; `First picture` is the first `first-frame` mark;
`Total` is `max(Ready, First picture)`. `Pages` is peak `WebAssembly.Memory` pages (64 KiB).

| file | read input | core import/parse | session create/add | scene JSON+buffers | page commit + first draw | box/hull | Ready | first picture | total | pages |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `sphere-100k.stl` | 34 | 200 | 204 + 220 | 51 | 891 | 0 | 1530 | 1514 | 1530 | 1089 |
| `sphere-300k.stl` | 63 | 423 | 184 + 133 | 83 | 1653 | 0 | 2476 | 2467 | 2476 | 1576 |
| `sphere-1m.stl` | 250 | 1677 | 189 + 167 | 216 | 1155 | 0 | 3789 | 3778 | 3789 | 3576 |
| `sphere-100k.3mf` | 14 | 1295 | — | 46 | 466 | 218 | 2026 | 1846 | 2026 | 1687 |
| `sphere-300k.3mf` | 30 | 3215 | — | 90 | 734 | 620 | 4502 | 4092 | 4502 | 2916 |
| `sphere-1m.3mf` | 44 | 9899 | — | 229 | 1194 | 1442 | 11821 | 11368 | 11821 | 6187 |
| `w25-1m.3mf` | 44 | 7889 | — | 227744 | 979 | 45867 | 282848 | 235831 | 282848 | 5844 |

The `sphere-1m.3mf` and `w25-1m.3mf` peaks are ~405 MB and ~383 MB of wasm memory (6,187 and
5,841 pages of 64 KiB); the tab limit is 4 GB (65,536 pages). STL peaks are 234 MB for 1M
triangles. The 3MF memory peak is dominated by the XML DOM (`Vec<Vertex>`, `Vec<Triangle>`,
per-element `String`/`Box<str>` and serde buffers), not by the final scene buffers
(6 MB positions + 12 MB indices).

## Native core route (ms, median of 3; CPUs 32-35)

| file | read/load | finish/session | `load_scene` (core load + scene pack) |
|---|---:|---:|---:|
| `sphere-100k.stl` | 68 | 2 | 91 |
| `sphere-300k.stl` | 170 | 3 | 273 |
| `sphere-1m.stl` | 767 | 33 | 1129 |
| `sphere-100k.3mf` | 578 | — | 580 |
| `sphere-300k.3mf` | 1599 | — | 1637 |
| `sphere-1m.3mf` | 5029 | — | 5646 |
| `w25-1m.3mf` | 4470 | — | 48110 |

Native `load_scene` for STL includes `read_model_file` + `finish_model_file` again plus
scene packing; for 3MF `load_scene` = `load_project` + `project_scene` packing. The native
`ares --info` wall times on the same files were 2.4 s (`sphere-1m.stl`), 8.7 s
(`sphere-1m.3mf`) and 67.8 s (`w25-1m.3mf`), including CLI startup/preset work.

### `perf` self-time, top functions

`w25-1m.3mf` (30,503 samples on the stripped build; unstripped run 16,736 samples):

| % self | function |
|---:|---|
| 80.59 | `ares_core::mesh_slicer::vertex_face::opposite_face_neighbors` |
| 1.59 | `<quick_xml::events::attributes::IterState>::next` |
| 1.07 | `core::str::converts::from_utf8` |
| 0.91 | `malloc` |
| 0.75 | `__memmove_avx_unaligned` |
| 0.71 | `<ares_core::project::xml::expat::normalizer::Normalizer>::attributes` |
| 0.70 | `cfree@GLIBC_2.2.5` |
| 0.65 | `ares_core::project::xml::expat::entities::expand_inner` |
| 0.62 | `memchr::arch::x86_64::memchr::memchr3_raw::find_avx2` |
| 0.55 | `_int_malloc` |

`sphere-1m.3mf`:

| % self | function |
|---:|---|
| 7.44 | `<quick_xml::events::attributes::IterState>::next` |
| 5.31 | `malloc` |
| 4.85 | `core::str::converts::from_utf8` |
| 4.78 | `ares_core::project::xml::expat::entities::expand_inner` |
| 4.34 | `<ares_core::project::xml::expat::normalizer::Normalizer>::attributes` |
| 3.30 | `cfree@GLIBC_2.2.5` |
| 3.01 | `ares_core::project::xml::expat::normalize` |
| 2.60 | `ares_core::project::xml::expat::escape::escape_attribute` |
| 2.44 | `realloc` |
| 2.41 | `_int_malloc` |

Grouped: XML/string work 59.5 %, allocator/collections 27.3 %, zip/inflate 2.6 %,
mesh/session 2.2 %, other 8.3 %. `sphere-1m.stl` self-time is `connectivity::exact` 37.1 %,
`EdgeHasher` 14.5 %, `Drain` 7.8 %, `its_volume` 5.7 %, `RandomState::hash_one` 4.2 %,
`repair::volume::calculate` 4.1 %, `index_linked` 3.3 %, `check_normal` 2.4 %,
`load_with_header` 1.7 %, `opposite_face_neighbors` 1.6 %.

## Original 2.5.5 window

| file | load line | end line | ms |
|---|---|---|---:|
| `sphere-1m.stl` | `load_files: normal_paths` 07:23:36.458145 | `finished load_model_objects` 07:23:39.864441 | 3406 |
| `sphere-1m.3mf` | `load_files: normal_paths` 07:24:37.168657 | `update_slice_print_status` 07:24:43.831657 | 6663 |
| `w25-1m.3mf` | `load_files: normal_paths` 09:17:24.944076 | `update_slice_print_status` 09:20:03.161760 | 158218 |

## Stages above 1 s, causes and proposed repairs (largest gain first)

1. **`w25-1m.3mf` `platerScene` 227,744 ms (native 48,110 ms; 80.6 % of native perf in
   `opposite_face_neighbors`).** `pack_project_scene` calls both
   `volume.is_splittable()` (`crates/ares-wasm/src/scene.rs:190`) and
   `volume.mesh_health()` (`:195`, object health `:217`); each independently calls
   `opposite_face_neighbors` (`crates/ares-core/src/mesh_slicer/vertex_face.rs:52`), whose
   `pair_edge` (`:71`) scans every face incident to `first` for every edge. The cylinder's two
   cap-centre vertices have 250,000 incident triangles, so the scan is O(V²) and runs twice
   (native ~24 s + 24 s; wasm ~114 s + 114 s). Repair: build the opposite-face adjacency once
   in O(n) from an edge→face hash map (or half-edge map), share that one adjacency between
   `has_second_patch` and `open_edges`, and cache it on the mesh geometry; expected 227.7 s →
   <0.5 s wasm (48.1 s → <0.2 s native), gain ~227 s. Same function also costs 1.6 % of the
   `sphere-1m.stl` perf run.
2. **`w25-1m.3mf` box/hull `platerObjectInfo` 45,867 ms (sphere-1m 3MF 1,442 ms).**
   `ObjectInfoNotice` → `plater.objectInfo` → `object_line` → `merge_bounds`
   (`crates/ares-core/src/plater/session/object_info.rs:271`) calls
   `part.mesh().convex_hull_3d()` (`crates/ares-core/src/project/domain/mesh/geometry.rs:187`)
   just to obtain the min/max box. Quickhull (`crates/ares-core/src/geometry/quickhull/mod.rs:17`)
   over 500,002 vertices, including the 250,000-point coplanar cap rims, takes 45.9 s in wasm
   (1.4 s for the sphere). Repair: use the O(n) local vertex bounds/transformed bounding box
   (`MeshGeometry::local_bounds`, `transformed_bounding_box`) for the object-info size line;
   expected 45.9 s → <10 ms for `w25-1m.3mf` and 1.44 s → <10 ms for `sphere-1m.3mf`.
3. **3MF `importThreeMf` 9,899 ms (`sphere-1m.3mf`), 3,215 ms (`sphere-300k.3mf`), 7,889 ms
   (`w25-1m.3mf`); native `load_project` 5,029 / 1,599 / 4,470 ms.** Native perf attributes
   87 % to XML parsing + allocations (59.5 % XML/string, 27.3 % allocator/collections), 2.6 %
   to zip/inflate and 2.2 % to mesh preparation. `ModelDocument` is deserialized by
   `quick_xml::de` through `read_document` (`crates/ares-core/src/project/model_xml/document.rs:89`)
   into one `ModelDocument`/`Mesh`/`Vertex`/`Triangle` struct per XML element
   (`crates/ares-core/src/project/model_xml.rs:204,253,263,270`), then copied again in
   `mesh_prepare::prepare` (`crates/ares-core/src/project/load/mesh_prepare.rs:14`), which
   also computes `its_volume` twice (`:34` via `indexed_winding.rs:7` and `:35`). Repair:
   stream the model XML with `quick_xml::Reader` directly into flat `f32`/`u32` buffers
   (skipping the per-element DOM and `String` attributes), and compute signed volume once
   while converting; expected 9.9 s → ~1 s wasm (5.0 s → <0.6 s native) and the wasm peak
   from 405 MB toward the ~100 MB final mesh/scene size.
4. **STL `geometryFileRead` 1,677 ms (`sphere-1m.stl`; native `read_model_file` 767 ms).**
   `stl::repair::into_mesh` (`crates/ares-core/src/stl/repair.rs:84`) calls
   `connectivity::exact` (`:102`; 3 million edge hash inserts in
   `crates/ares-core/src/stl/repair/connectivity.rs:157`), `finish_normals`, and
   `shared_vertices::index_linked` (`:133`); perf self-time is 37.1 % `connectivity::exact`
   + 14.5 % `EdgeHasher` + 7.8 % `Drain` + 5.7 % `its_volume`. Repair: for a valid closed
   binary STL, build the vertex/edge adjacency in one pass with a flat open-addressed edge
   table (or skip the full admesh repair when the parsed manifold is already closed and
   consistently wound) and reuse the computed volume; expected 1.68 s → ~0.5 s wasm
   (0.77 s → ~0.3 s native).
5. **Page commit + first frame 1,155 ms (`sphere-1m.stl`), 1,194 ms (`sphere-1m.3mf`),
   979 ms (`w25-1m.3mf`; 734 ms at 300k, 466 ms at 100k).** The interval from the state
   update carrying the new `Scene` to the first model draw is dominated by the first
   `renderer.render` call in `Viewport.#draw` (`web/app/src/viewport/Viewport.ts:764-777`):
   the first draw uploads the 18 MB position/index buffers and rasterizes 1M triangles in
   headless SwiftShader (draw-start → first-frame 411–595 ms for `sphere-1m.stl` and
   710 ms for `w25-1m.3mf`; the second draw is 3–7 ms). `Viewport.setScene` itself is
   0.1–0.2 ms (`:530-551`); the remaining 0.2–0.4 s before the draw is React commit and the
   `ViewportView` effects (`web/app/src/viewport/ViewportView.tsx:260-278`). With viewer
   probes enabled, `instancesProbe` also hashes all position/index bytes through
   `volumeDigest` (`web/app/src/viewport/viewerProbe.ts:20,76`), adding 1–12 s per render
   at 1M triangles; `?probes=0` removes that automation-only cost. Repair: keep the first
   upload out of the render task (create the BufferGeometry/attributes in `setScene` or
   upload before the first draw) and avoid a second scene build for unchanged positions;
   expected 1.2 s → the upload/draw floor (~0.4–0.7 s in SwiftShader; milliseconds on a
   hardware GPU). (This item is the smallest of the five and is listed last.)
6. **Original window comparison.** For `sphere-1m.stl` the original takes 3,406 ms versus
   Ares' 3,789 ms total (page) / 1,129 ms native `load_scene`; for `sphere-1m.3mf` the
   original takes 6,663 ms versus Ares' 11,821 ms total (9,899 ms core import + 1,442 ms
   box/hull + 1,194 ms page). The largest gaps are therefore the XML parser and the
   object-info hull. For `w25-1m.3mf` the original takes 158,218 ms, of which
   `_generate_volumes_new` spends 152.6 s (`09:17:30.394` → `09:20:02.978`); Ares' 282.8 s
   is still 1.8× slower, and the quadratic neighbor scan (item 1) plus object-info hull
   (item 2) account for 273.6 s of that difference.

## Notes

- No edge geometry is built on open in 0.1.122: the wireframe/edge path exists only in the
  Simplify preview (`useSimplifyPreview.ts::wireframeLines`); the default open creates no
  edge lines. No selection-box/hull is built on open either; the only hull computed on open
  is the object-info `merge_bounds` hull in item 2.
- Scene JSON is small (25–27 KB metadata for 1M files); `sceneResult` takes 18 ms for
  1.5 M positions + 3 M indices, metadata JSON parse <1 ms, and the buffers are transferred
  zero-copy. Three.js geometry setup is 0.1–0.2 ms; first draw is 1–12 ms. The cost is in the
  worker's core parse/build and scene packing, not in the transfer or Three.js.

## Repairs 1 and 2 measured

Branch `w25/todo806-neighbours-0101` from `177ef17c45`:
`5493f0b644`/`5107aa71fc` (opposite-face neighbours in one pass and one cached
topology per mesh), `f3b3722d8f`/`355ba3c6ff` (object-info bounds and rotated
instance boxes from vertices). Tests: the old scan is the reference on 200
random non-manifold/duplicate/reversed meshes; the 250k-valence cylinder runs
in 0.29 s (57.3 s before); object-info texts match the hull reference for 50
random rotations on three fixtures; existing fix-model/instance-bounds tests
pass. Results are bit-identical; only timing changed.

Browser release, ms median, same method (`?probes=0`, CPUs 32-35):

| file | read | core parse/import | scene JSON+buffers | page commit+draw | box/hull | Ready | first picture | total | pages |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `sphere-100k.stl` | 35 | 158 | 47 | 261 | 0 | 982 | 970 | 982 | 1089 |
| `sphere-300k.stl` | 63 | 451 | 111 | 190 | 0 | 1218 | 1207 | 1218 | 1576 |
| `sphere-1m.stl` | 173 | 1672 | 409 | 278 | 0 | 3007 | 2996 | 3007 | 3576 |
| `sphere-100k.3mf` | 11 | 1265 | 51 | 375 | 5 | 1832 | 1594 | 1832 | 1421 |
| `sphere-300k.3mf` | 21 | 3422 | 123 | 406 | 10 | 4170 | 4000 | 4170 | 2919 |
| `sphere-1m.3mf` | 52 | 10738 | 417 | 433 | 29 | 11844 | 11595 | 11844 | 6190 |
| `w25-1m.3mf` | 52 | 9231 | 349 | 299 | 25 | 10328 | 9978 | 10328 | 5841 |

Native core, ms median (CPUs 32-35; load/read | finish | scene):
100k STL 87/2/120; 300k STL 241/6/450; 1M STL 1092/45/1837;
100k 3MF 809/—/792; 300k 3MF 2263/—/2294; 1M 3MF 7951/—/8215;
`w25-1m.3mf` 6123/—/6429 (from 4470/—/48110 before the fixes; native load
numbers are noisy under shared CPU).

`w25-1m.3mf` `platerScene` falls from 227,744 ms to 349 ms (native 48,110 →
~5–6.4 s), its object-info hull from 45,867 ms to 25 ms, and total open from
282,848 ms to 10,328 ms; `sphere-1m.3mf` object-info hull falls from 1,442 ms
to 29 ms.

### `convex_hull_3d` sites that use only a box or extent

- Repaired: `plater/session/object_info.rs::merge_bounds` (open→Ready) and
  `project/domain/placement/instance_box.rs::merge_instance_volume_bounds`
  (rotated selection box on move/rotate; axis-aligned `local_bounds` path
  unchanged).
- Still using a hull for bounds only, outside those two paths:
  `project/domain/placement.rs::instance_convex_hull_bbox` (saved-plate
  placement/assembly), `project_slice/state/print_volume/bounds.rs::
  hull_or_vertices_bounds` and `state.rs::{calc_print_volume_state,
  has_local_extent}` (print-volume gate/validation),
  `print/validate/estimated_tower/geometry.rs` (estimated-tower z extent), and
  `project_slice/center_of_mass/markers.rs::hull_bounds` (center-of-mass
  overlay box).
- Hull vertices are genuinely needed (faces/2D hull/edge existence) in
  `plater/arrange_job/polygon.rs`, `plater/auto_orient/mesh.rs`,
  `plater/lay_on_face.rs`, `project/domain/shared_mesh.rs`,
  `project/domain/split.rs`, and `project_slice/gcode_emit/footprint.rs`.

## Repair 3 measured

Branch `w25/todo806-mesh-stream-0101`: `490e2a02fb` streams the mesh payload in
the normalizer; `92910f461a` adds the mesh-element behaviour test;
`570d094906` keeps triangle indices and sparse paint/property buffers, moves
the element state into `expat/mesh.rs` (`Element::attribute`/`finish`) and
matches `<vertex>` under `<vertices>` and `<triangle>` under `<triangles>`
inside the open mesh. `Triangles` no longer needs a hand-written
`Deserialize`. Proof run on the final tree: **2503 project files, 0 differ**
(each file in its own process against `b-old-perfile.tsv`); test red with the
empty-mesh reader (`left 0`, `right 1` at `volumes().len()`), green on the
fix; `cargo nextest run -p ares-core --no-fail-fast`: 675 passed, 1 skipped;
`cargo check -p ares-wasm --target wasm32-unknown-unknown` exit 0.

Native core `load_project` total, ms (CPUs 32-35, 3 runs):

| file | runs | median | before repair 3 (load/scene) |
|---|---|---:|---:|
| `w25-1m.3mf` | 1549 / 1517 / 1599 | 1549 | 6123 / 6429 |
| `sphere-1m.3mf` | 2111 / 2048 / 2215 | 2111 | 7951 / 8215 |

Browser release, `?probes=0`, CPUs 32-35 idle, time from file given to Ready
status, 3 runs each. The 0.1.124 page and this branch's page were measured
back-to-back with the same Playwright spec and files:

| file | 0.1.124 runs (ms) | 0.1.124 median | this branch runs (ms) | this branch median |
|---|---:|---:|---:|---:|
| `w25-1m.3mf` | 8102 / 7880 / 8021 | 8021 | 4614 / 4076 / 3825 | 4076 |
| `sphere-1m.3mf` | 10222 / 11596 / 10712 | 10712 | 4854 / 5669 / 4111 | 4854 |

## STL measurement (part C)

Files: `sphere-1m.stl` (binary, 50.0 MB) and `sphere-1m-ascii.stl` (ASCII
conversion of the same 1,000,000 facets, 201 MB). Three runs each, medians,
CPUs 32-35. Original is OrcaSlicer 2.5.5 `load_files: normal_paths` →
`finished load_model_objects`: **3406 ms** binary, **9453 ms** ASCII.

Native core, ms: `read` is reading the file bytes; `parse` and
`repair/neighbours` are the two parts of `stl::load` inside
`read_model_file`; `finish` is `finish_model_file`; `scene transfer` is
`load_scene` minus its core `load_model`; total is `load_scene` (core load +
scene pack).

| file | read | parse | repair/neighbours | finish | scene transfer | total | original |
|---|---:|---:|---:|---:|---:|---:|---:|
| binary `sphere-1m.stl` | 49 | 58 | 491 | 24 | 599 | 1246 | 3406 |
| ASCII `sphere-1m-ascii.stl` | 197 | 1658 | 475 | 22 | 1585 | 3800 | 9453 |

Browser release, ms, `?probes=0`, same method (3 cold opens per file, page
reload each): `read` is `File.arrayBuffer()` (first read plus the state copy);
`parse+repair` is `readModelFileGeometry`; `session` is
`prepareGeometryFiles` + `addGeometryFiles`; `scene` is the final
`plater.scene()` + layout; `first frame` is the first animation frame after
the scene commit; `Ready` is the status. Browser timing keeps parse and repair
inside one worker call.

| file | read | parse+repair | session | scene | first frame | Ready | original |
|---|---:|---:|---:|---:|---:|---:|---:|
| binary `sphere-1m.stl` | 195 | 1852 | 147 | 461 | 3211 | 3377 | 3406 |
| ASCII `sphere-1m-ascii.stl` | 659 | 6520 | 186 | 510 | 8329 | 8480 | 9453 |

Largest parts:

1. ASCII parsing (`stl/ascii.rs`): **1658 ms native / 6520 ms browser**, 72%
   of the ASCII browser open. `Cursor::line` allocates a `Vec` for every
   `endloop` and `endfacet` line (2 million allocations per file), and
   `facet_count` scans the whole file once more. Removing the per-facet
   allocations and checking markers in place is a pure calculation change;
   expected saving 300–500 ms native and 1.5–2.5 s browser.
2. STL repair/neighbours (`stl/repair/connectivity.rs::exact`): **491 ms
   native**, the larger part of the binary browser `parse+repair` 1852 ms.
   `connect_exact_edges` builds a `HashMap` with capacity `facets*3/2` for
   `facets*3` edge entries, so it resizes and rehashes once; pre-sizing to
   the edge count (and packing the key) is a pure calculation change;
   expected saving 100–200 ms native and 0.3–0.5 s browser.

### Part C step carried out

Branch `w25/todo806-stl-0101`: `5614ce1c9c` checks the ASCII `endloop` and
`endfacet` markers in place (no per-facet `Vec` allocation, marker line length
by `position`). Pure calculation change: all **89** STL files in `tests/parity`
save byte-identical project archives before and after
(`stl-old-hashes.tsv` vs `stl-new-hashes.tsv`). Core tests: 675 passed,
1 skipped; `clippy4.sh` all five checks exit 0.

The edge-map reservation (`facets * 3` instead of `facets * 3 / 2`) was
measured and taken back. Native load, 1M binary STL: max RSS **263,324 KB**
with the reservation vs **204,436 KB** without (+28.8%); instructions
1,969,600,536 vs 1,991,469,717; cache misses 10,524,707 vs 9,151,762; repair
637/791 ms vs 689/566 ms (no ≥5% win). 5M binary STL: max RSS **1,665,616 KB**
vs **1,190,016 KB** (+40.0%); instructions 9,845,976,291 vs 9,954,938,996;
cache misses 57,597,711 vs 52,487,222. Browser wasm memory: 1M **4,549 pages**
vs **3,621 pages** (+25.6%); 5M **24,988 pages** vs **17,564 pages** (+42.3%).
The map holds only open edges because paired edges are removed, so the extra
capacity is never used.

## Plan: streaming 3MF `<vertices>` and `<triangles>` (repair 3)

The present reader stays for the document skeleton: relationships, metadata,
`<resources>` objects/components/colour groups, `<build>` transforms and all
non-mesh fields still go through `expat::normalize` and the existing serde
`ModelDocument` reader (`project/load/graph.rs:load`). Only the mesh payload
changes. For each model entry (root and external `3D/Objects/*.model`) a
`quick_xml::Reader` stream runs over the same expat-normalized bytes: it enters
at the `<mesh>` child of a resource `<object>` and leaves at `</mesh>`, and
inside that range consumes only `<vertices>/<vertex x= y= z=>` and
`<triangles>/<triangle v1= v2= v3= paint_supports= paint_color=
paint_fuzzy_skin= paint_seam= face_property=>`, writing flat `Vec<[f32;3]>`
and `Vec<[u32;3]>` plus flat paint-code and `face_property` side buffers in
document order. Everything outside `<mesh>` is skipped by the stream and parsed
by the existing reader; the reader's `Mesh` fields are a custom deserialize
that skips those two payload containers and attaches the flat mesh for the
same object id/order.

Attributes and defaults use the existing rules: missing `x/y/z` and
`v1/v2/v3` are 0, absent paint codes and `face_property` are empty,
`pid/p1/p2/p3` remain accepted and ignored, `TriangleCodes` validates the same
hex tree and errors, and `official_attributes` duplicate/unknown handling is
preserved. Element order/count rules stay as in
`3mf-import-attribute-defaults-and-colour-groups.md`; `validate_vertices`,
`validate_indices`, `inherit_metadata_names` and colour-group resolution run
at the same point and in the same order.

On error, `expat::normalize` reports encoding/illegal-character/entity/tag
errors first as today; a streaming parse error returns the same
`invalid_xml(XmlRole::Model, reason)` / `SliceError::model_read` text and no
partial project is published. A malformed vertex/triangle drops the streaming
buffers with the failed document; validation errors (`project mesh vertices
must be finite`, missing vertex, repeated identity) keep their present
messages and order. Deferred: settings, relationships and model_settings keep
the serde reader unchanged.
