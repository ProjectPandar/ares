# ARD-0142: Mesh Boolean port boundary and engine choice

Status: slice 1 implemented (`geometry/mesh_boolean` wrapper, `manifold-rust` 0.19.10).

## 1. Upstream 2.5.5 call sites, inputs, options, results and texts

### Mesh Boolean gizmo (`GLGizmoMeshBoolean.cpp`)

- `GLGizmoMeshBoolean::on_get_name` (`:138`) is `"Mesh Boolean"`. It is
  activable only for one full instance with more than one selected volume
  (`:143-146`). Ray hits choose a volume from every volume of the object
  (`:58-108`, raycaster `set_only_support_model_part_flag(false)` at `:209`),
  not only model parts; a volume can be source or tool.
- Operations and labels: `Union`, `Difference`, `Intersection` (`:309-319`);
  `Part 1`/`Part 2` or `Subtract from`/`Subtract with` (`:323,352`); `Select`/
  `1 selected` (`:323-378`); `Delete input` checkbox for difference and
  intersection (`:401,421`), absent for union. Both meshes are copied and
  transformed by their volume matrices (`m_src.trafo`/`m_tool.trafo`, `:95-102,
  383-386,403-406,423-426`), so the result is in object coordinates. The
  instance matrix is not applied here; the new volume keeps the object
  placement.
- Calls: `MeshBoolean::mcut::make_boolean(src, tool, results, "UNION")`
  (`:388`), `"A_NOT_B"` (`:408`), `"INTERSECTION"` (`:428`). Only
  `*results.begin()` is used. On success it snapshots `"Mesh Boolean"`
  (`:472`) and calls `generate_new_volume`; on an empty result it pushes the
  plater warning `"Unable to perform boolean operation on selected parts"`
  (`:44,396,416,436`). There is no exception handler around `make_boolean`.
- `generate_new_volume` (`:470-536`): `add_volume_from_object_mesh` centers
  the result mesh and puts the shift in the new volume offset, assigns a new
  volume id, copies the source `config`, `type` and `material_id`; it does
  **not** copy the old volume transform (`Model.cpp:1443-1454`). Paint is
  saved only when the app config `keep_painting` is true and the volume is
  painted, a model part and non-empty (`:220-238`); union and intersection
  pass both source and tool paintings, difference passes only source. Saved
  meshes are transformed by their volume matrices before
  `restore_painting(..., true)` remaps supported/seam/mmu/fuzzy bitstreams
  (`GLGizmoMeshBoolean.cpp:391,411,431,482-484`; `Model.cpp:2177-2218`). Name
  becomes `<source name> - union|difference|intersection` (`:486-499`). The
  source volume is deleted; the tool volume is deleted only when `Delete
  input` is set (`:504-513`). `ensure_on_bed()` runs unless the object was
  sinking and remains below the threshold (`:515-519`). The comment at
  `:515-517` records the mcut coplanar nudge. Selection returns to
  `SelectSource` (`:533-535`).
- `ModelObject::make_boolean` (`Model.cpp:1368-1386`) is a second, currently
  uncalled adapter: it requires exactly one source volume, calls mcut
  `make_boolean`, clears volumes and adds each returned mesh as
  `MODEL_PART` named `<object>_1...`. `ModelObject::merge_volumes`
  (`Model.cpp:2383-2435`) currently uses its `#if 1` plain transformed-mesh
  merge (`:2402-2412`); the `#else` CGAL `MeshBoolean::cgal::merge` at `:2420`
  is disabled and has no callers in 2.5.5.
- `MeshBoolean::mcut::make_boolean` (`MeshBoolean.cpp:1012-1024`) converts
  float `TriangleMesh` to double mcut arrays, runs `do_boolean` and appends one
  non-empty result mesh. `do_boolean` (`:948-1010`) splits connected
  components (`its_split`), special-cases empty source/cut, applies each
  difference cut sequentially with re-splitting, applies each union source
  against each cut part, and intersects every pair. `do_boolean_single`
  (`:822-946`) creates an mcut context, maps `"A_NOT_B"/"UNION"/"INTERSECTION"`
  to fragment filters, dispatches with `MC_DISPATCH_ENFORCE_GENERAL_POSITION`,
  falls back to merging the inputs for a failed union, and concatenates all
  returned connected components (flipping winding for below/outside
  fragments). It does not validate watertightness, orientation or
  self-intersection; output is cast back to `float`. The C library is
  GPL-3.0-or-later or commercial (`deps_src/mcut/LICENSE.txt`), about 30k
  lines, and uses Shewchuk exact predicates plus symbolic perturbation.

### Export of one mesh (`Plater.cpp`, `CSGMesh/`)

- FFF export currently uses `mesh_to_export_fff_no_boolean` (`Plater.cpp:
  20198-20240`), because `EXPORT_WITH_BOOLEAN` is `0` (`:20149-20150,
  20312-20318`). It collects `model_to_csgmesh` with
  `mpartsPositive | mpartsNegative | mpartsDoSplits` (`:20204-20205`; split
  parts become Push/Pop unions, `ModelToCSGMesh.hpp:26-95`). All-positive
  models merge positive parts directly (`:20208-20209`); otherwise it calls
  CGAL `check_csgmesh_booleans` and only when its failure iterator is `end`
  runs `perform_csgmesh_booleans` (CGAL, `:20210-20215`). Any exception leaves
  an empty mesh.
- On empty output it shows
  `"Unable to perform boolean operation on model meshes. Only positive parts
  will be exported."` (`:20217-20220`) and falls back to merging every
  `is_model_part()` volume transformed by its matrix (`:20222-20227`); then
  it transforms by the selected instance, or all instances when `instance_id
  == -1` (`:20229-20238`).
- `Plater::combine_mesh_fff` (`:20084-20147`) is the mcut variant used by
  `ObjectList::boolean` (`GUI_ObjectList.cpp:3524-3590`, snapshot `"boolean"`,
  keeps object name/config, remaps positive-part paint per instance, removes
  selected objects) and by SLA export when `get_mesh_to_print()` is empty
  (`Plater.cpp:20246-20248`). It uses `mpartsPositive | mpartsNegative`
  (`:20090-20091`), checks with CGAL `check_csgmesh_booleans` (`:20095-20104`),
  runs `perform_csgmesh_booleans_mcut` (`:20107-20108`), has a disabled CGAL
  retry (`#if 0`, `:20111-20120`), and on empty mesh notifies the caller with
  `"Unable to perform boolean operation on model meshes. Only positive parts
  will be kept. You may fix the meshes and try again."` plus one of
  `"Reason: part \"%1%\" is empty."`, `"does not bound a volume."`,
  `"has self intersection."`, or `"\"%1%\" and another part have no
  intersection."` (`:20093-20103`), then falls back to merging positive parts.
- `csg::check_csgmesh_booleans` (`PerformCSGMeshBooleans.hpp:266-327`) converts
  each part with CGAL `EpicKernel` (`Exact_predicates_inexact_constructions`),
  rejects empty, not-closed/not-bounding-a-volume, and self-intersecting
  meshes, logs `"check_csgmesh_booleans fails! mesh i/n ..."`, and returns
  `BooleanFailReason` + part name; the mcut overload (`:329-365`) checks only
  emptiness. `perform_csgmesh_booleans_cgal` (`:165-213`) evaluates Push/Pop
  CSG stacks with CGAL `corefine_and_compute_{union,difference,intersection}`
  and `throw_on_self_intersection(true)`; failure throws
  `"CGAL mesh boolean operation failed."` (or HardCrash on SIGSEGV/FPE,
  `MeshBoolean.cpp:458-481`). `perform_csgmesh_booleans_mcut` (`:215-259`)
  runs the same stack through mcut `do_boolean`.
- `MeshBoolean::cgal::triangle_mesh_to_cgal` (`MeshBoolean.cpp:167-214`)
  orients the polygon soup, requires a closed mesh (`"Mesh not watertight"`),
  and orients outward; `does_bound_a_volume`/`empty` are at `:652-660`.

### `CutSurface.cpp` and the command line

- `Slic3r::cut_surface` (`CutSurface.cpp:559-651`) takes 2D `ExPolygons`
  shapes, projected model meshes and an `IProjection`; it filters triangles by
  projected AoI/angle, converts to `CutMesh` with `EpicKernel` (`:105-113`),
  runs `CGAL::Polygon_mesh_processing::corefine` (`:1452-1456`,
  `throw_on_self_intersection(false)`, shape `do_not_modify`), flood-fills
  inside/outside faces, selects the best projection by distance, and returns
  an open `SurfaceCut` (vertices, triangles, contour loops). `cut2model`
  (`:653-715`) extrudes the patch between front and back projections into a
  closed mesh; `EmbossJob.cpp:497,519` runs it for `CreateSurfaceVolumeJob`/
  `UpdateSurfaceVolumeJob`, and `cut_surface_to_its` (`:1228-1320`) handles
  text/SVG use-surface. Errors are `JobException`: `"Font doesn't have any
  shape for given text."`, `"There is no valid surface for text projection."`,
  `"Bad input data for CreateSurfaceVolumeJob."`, `"Bad input data for
  UseSurfaceJob."` (`EmbossJob.cpp:290-333,496,518,1329,1383,1402`). This is
  an open-surface corefinement/classification problem, not a closed solid
  boolean.
- CLI reach in 2.5.5: `OrcaSlicer.cpp` never calls `MeshBoolean`,
  `Plater::combine_mesh_fff`, `ModelObject::make_boolean` or `CutSurface`.
  `--export-stl/--export-stls` uses `store_stl(..., ModelObject*, ...)`
  (`OrcaSlicer.cpp:6455-6466,8408-8427`; `Format/STL.cpp:53-57`), which calls
  `ModelObject::mesh()` (`Model.cpp:1688-1713`) — merged positive model parts
  only, no negative-part boolean and no warning. Slicing applies negative
  volumes separately in the slicer; it does not call these boolean helpers.
  GUI `ObjectList::boolean` is the only caller of `combine_mesh_fff`, and
  `EmbossJob` the only caller of `CutSurface`. Therefore CLI parity for 0.1.119
  does not change unless a new CLI route is added; the three users are the GUI
  gizmo, GUI export/merge (and its WASM/CLI equivalents when added), and
  text/SVG use-surface.

## 2. Pure-Rust options (no C/C++ dependency)

| Option | License | Coplanar faces | Determinism native/WASM | WASM size added | Assessment |
| --- | --- | --- | --- | --- | --- |
| Own port of mcut-style exact predicates + corefinement + retriangulation | Ares (AGPL/GPL compatible) | Exact predicates; must reproduce mcut's perturbation policy or choose exact symbolic | Full control; pure Rust | Unknown, likely 300–800 KiB | 30k-line mcut has a large state machine; porting only the subset still needs exact 3D predicates, arrangement, winding, triangulation, and open-surface corefine for CutSurface. High effort/risk; only path that gives one implementation for closed booleans and open `CutSurface`. |
| `manifold-rust` 0.19.10 (pure Rust port of Manifold 3.5.4) | Apache-2.0 (deps: clipper2-rust BSL-1.0, dashu MIT/Apache, glam MIT/Apache) | Exact engine has explicit coplanar handling and exact rational fallback; coplanar probe matched CGAL volumes/sections exactly | Deterministic; README says `parallel` is bit-identical to sequential; WASM single-threaded | 784 KiB raw / 274 KiB gzip in a minimal Auto probe (baseline 18 KiB / 7 KiB) | Best fit. Exact engine matches CGAL/mcut on all ordinary closed cases; `Auto`/robust engine accepts closed self-intersecting meshes (open meshes are rejected as `NotClosed`); returns empty mesh for disjoint intersection. |
| `boolmesh` 0.2.3 | MPL-2.0 (dep: glam MIT/Apache) | Uses Manifold-style BSP/arrangement with `eps = 1e-12` f64; coplanar probe matched CGAL exactly | Deterministic sequential; optional rayon; no exact robust fallback | 244 KiB raw / 91 KiB gzip | Small and fast, matches CGAL on valid cases; but self-intersecting inputs give different volumes, open meshes error, and disjoint intersection returns `Err("empty pos matrix")` instead of an empty result. |
| `csgrs` 0.20.1 | MIT | BSP tree with fixed `EPSILON = 1e-8` f64 / `1e-4` f32; no exact predicates | HashMap/rayon may affect ordering unless pinned; deterministic serial | Large default dependency set (rapier/geo/image) unless features trimmed | Convenient API but weak for near-coplanar/self-intersecting printing meshes; not selected for the probe. |
| `truck-shapeops` 0.5.0 | Apache-2.0 | B-rep exact-ish shell boolean, not a triangle-mesh boolean | Pure Rust, deterministic | Small | Needs a B-rep shell/face representation and trimming; wrong abstraction for triangle meshes and paint/volume data. |
| `crater-mesh` 1.1.0 | MIT | Claims exact CPU/GPU booleans, but ~220k LOC and very new | Not established | Likely large (wgpu/WebGPU features) | Too new/large for a parity kernel now; keep as future check. |

The `manifold-rust` robust engine (README) uses exact rational arithmetic and
is swept over Thingi10K; it is the only pure-Rust candidate here with an
explicit self-intersection/non-manifold recovery path. Its exact engine has
the same closed-solid contract as Manifold; the wrapper must convert
`NotClosed`/empty status into Ares typed results.

## 3. Probe results and what “equal” means

Probe: `tools/chain-probe/mesh-boolean.cpp` calls the copied 2.5.5 mcut
adapter (`make_boolean`/`do_boolean`/`do_boolean_single`) and the copied CGAL
`check_csgmesh_booleans` + `perform_csgmesh_booleans` stack; the candidate
harness (`tools/chain-probe/mesh-boolean-candidate.rs`, crates.io 0.19.10 /
0.2.3) calls `manifold-rust` (strict and `from_mesh_gl_robust` + `Auto`) and
`boolmesh`. Inputs were generated deterministically for: two overlapping
boxes; boxes with coplanar faces; boxes touching on an edge and at a point;
sphere vs cylinder; one box inside another; very different sizes (1000 vs
0.5); open box; two overlapping cubes in one self-intersecting mesh; and
three parts. Volumes and three horizontal section areas were computed for
every output.

Observed results (volume; sections agree with volume in every successful
case):

- **Ordinary closed cases (two boxes, coplanar, edge/point union/diff,
  sphere/cylinder, different sizes, inside):** CGAL and both Rust candidates
  agree exactly (to float print precision) on volume and sections. mcut agrees
  within its `ENFORCE_GENERAL_POSITION` nudge: e.g. coplanar union `1500.055`
  vs `1500`, two-box union `1720.046` vs `1720`, 1000/0.5 intersection
  `0.124969` vs `0.125`; mcut section differences are about `1e-4` relative.
- **Inside another solid:** mcut `make_boolean` returns both shells on union
  (`1064` vs correct `1000`), leaves the inner solid on difference (`1000` vs
  `936`), and returns empty for intersection; CGAL and both Rust candidates
  return `1000`, `936`, `64`. This is an mcut behavior the port must decide
  whether to preserve or fix.
- **Touching edge/point:** mcut union/difference match the exact solid;
  mcut intersection of edge-only/point-only contact reports empty (warning),
  CGAL reports empty success, `manifold-rust` returns an empty manifold with
  `NoError`, and `boolmesh` returns an error (`empty pos matrix`). CGAL union
  of edge-touching boxes fails with `CGAL mesh boolean operation failed.`;
  mcut and both candidates return the two-shell solid `2000`.
- **Open mesh:** mcut accepts it and returns wrong volumes (`1666.67`/`666.67`);
  CGAL check fails with `"Mesh not watertight"`; `manifold-rust` rejects it
  (`NotManifold` strict, `NotClosed` robust/Auto); `boolmesh` rejects with
  `"Input mesh must not contain boundary edges."` This matches the upstream
  export fallback path (CGAL rejects, caller keeps positive parts).
- **Self-intersecting closed mesh:** CGAL check rejects with `"part A has self
  intersection."`; mcut returns `18.125` union / `14.125` diff / `1.875` inter;
  `manifold-rust` strict returns `16.104 / 14.125 / 1.875`, Auto/robust
  `15.375 / 13.375 / 1.625`, and `boolmesh` `16.0625 / 14.125 / 1.875`.
  None agrees on union; the robust engine is the only candidate with a
  defined recovery policy.
- **Three parts (`A ∪ B − C`):** CGAL and both candidates return `936`;
  mcut export returns `1055` because its contained-part union bug propagates.

**What “equal” can mean:** same closed solid (equal signed volume and equal
sections at arbitrary planes) is the right semantic target and is achieved by
both Rust candidates on every valid closed input where CGAL is the reference.
It is **not** byte-identical mesh topology: triangle counts differ
(two-box union: mcut 52, CGAL 48, both candidates 36). Equal sections imply
the same slice contours at sample planes, but byte-identical G-code can still
differ from triangle order, seam/island ordering and float rounding; a future
E2E gate should compare volume + sections + sliced G-code for a small matrix,
not expect mcut vertex/triangle order. For cases where mcut itself is wrong
(contained parts, open/self-intersecting inputs), decide explicitly whether
to preserve the original result or adopt the exact solid; the recommendation
is to preserve upstream's CGAL-export fallback behavior and use the exact
engine for closed valid inputs.

## 4. Recommendation

Use `manifold-rust` as the engine, behind one new Ares-owned boundary in
`crates/ares-core/src/geometry/mesh_boolean/` (public API only; no crate
code in this research slice):

- `BooleanOp { Union, Difference, Intersection }`,
  `BooleanPart { mesh: IndexedTriangleSet, transform: Transform3d, op, stack }`,
  `BooleanResult { mesh: IndexedTriangleSet }`, `BooleanError { NotClosed,
  NotManifold, Empty, Engine }`; `evaluate(&[BooleanPart])` for the ordered
  multi-part CSG sequence and `boolean_pair(a, b, op)` for the gizmo.
- Policy inside the wrapper: reject non-closed inputs as upstream's CGAL
  export path does (callers keep the positive-part fallback); use the exact
  engine for closed manifold/self-intersection-free inputs (matches mcut and
  CGAL volumes/sections); use `from_mesh_gl_robust` + `Auto` for closed
  self-intersecting inputs; return empty for disjoint intersection rather than
  an error; preserve Ares volume metadata/paint/name in the model layer, not
  in geometry.
- `CutSurface` is an open-surface corefinement problem and cannot be built by
  calling a closed-solid boolean directly. Put its exact-predicate/corefine/
  retriangulation base in `geometry/corefinement` (reusing the same exact
  predicate layer and triangle arrangement primitives), then port
  `CutSurface.cpp` on top of it. If `manifold-rust`'s public exact arrangement
  API proves sufficient, it can back both modules; otherwise the own-port
  slice is limited to the open-surface corefine needed by `CutSurface` and
  shares predicates/retriangulation with the boolean wrapper.
- Slices, in order: (1) `geometry/mesh_boolean` wrapper + native/WASM probe
  parity matrix (valid closed solids, coplanar, touching, containment,
  multi-part, fallback/error mapping); (2) gizmo action in the model/wasm
  layer (two-volume selection, names, type/material/config, paint remap,
  undo `"Mesh Boolean"`, warning text); (3) single-mesh export CSG path and
  its two fallback messages, including `mpartsDoSplits` and instance/all
  transforms; (4) `geometry/corefinement` + `CutSurface` for text/SVG
  use-surface (TODO 728). CLI gains no mesh boolean until a CLI route is
  explicitly added; export-stl CLI currently merges positive parts only.

Engine choice: `manifold-rust` over `boolmesh` because it has exact rational
fallback/robust self-intersection handling, explicit coplanar handling,
Apache-2.0 licensing compatible with the project, and a tested WASM build;
`boolmesh` is smaller and matched ordinary cases but fails disjoint
intersection and self-intersecting union. The measured minimal Auto probe
adds ~766 KiB raw (~267 KiB gzip) to a WASM binary, far below the 25 MiB
engine budget. Keep the wrapper independent of `manifold-rust` internals so
the own-corefinement slice can replace or supplement it if `CutSurface`
needs an open-surface API.


## 5. Slice 1 implementation and engine dependency

The wrapper lives in `crates/ares-core/src/geometry/mesh_boolean/` and is
re-exported from `ares_core`:

- `IndexedTriangleSet { vertices: Vec<[f64; 3]>, triangles: Vec<[u32; 3]> }`
  and `BooleanResult { mesh: IndexedTriangleSet }`.
- `BooleanOp { Union, Difference, Intersection }`, `BooleanStackOp { Push,
  Continue, Pop }`, `BooleanPart { mesh, transform, op, stack }`.
- `boolean_pair(a, b, op)` for the gizmo and `evaluate(&[BooleanPart])` for
  ordered CSG stacks; errors are typed `BooleanError { NotClosed, NotManifold,
  Empty, Engine }`. Open/non-closed meshes return `NotClosed`; a disjoint
  intersection returns an empty mesh with success. Transforms are applied to
  vertices and mirrored transforms flip triangle winding before import.
- Import uses `Manifold::from_mesh_gl64_robust` and `BooleanEngine::Auto`:
  closed manifold meshes use the exact engine; closed self-intersecting
  meshes use the robust exact-rational engine. The output is converted back
  to `f64` vertices and `u32` triangles.

`manifold-rust` is pinned exactly at `=0.19.10`, `default-features = false`
(no `parallel` feature; single-threaded). `cargo tree` gains seven lockfile
packages: `manifold-rust` 0.19.10 (Apache-2.0, no build script, `forbid
(unsafe_code)`), `clipper2-rust` 2.0.4 (BSL-1.0, no build script, `forbid
(unsafe_code)`), `dashu-base` 0.5.1 (MIT OR Apache-2.0, no build script, no
unsafe blocks), `dashu-int` 0.5.1 (MIT OR Apache-2.0, build script emits only
a `force_bits` check-cfg, unsafe x86 carry intrinsics), `dashu-ratio` 0.5.1
(MIT OR Apache-2.0, no build script, unsafe `transmute`/`from_static_words`),
`num-modular` 0.6.5 (Apache-2.0, no build script, no unsafe), and
`static_assertions` 1.1.0 (MIT OR Apache-2.0, no build script, one unsafe
transmute in a macro body). The subtree also uses already-present `cfg-if`
1.0.4 (MIT OR Apache-2.0, no build script, no unsafe), `num-traits` 0.2.19
(MIT OR Apache-2.0, build script runs autocfg, unsafe cast helper),
`rustc-hash` 2.1.3 (Apache-2.0 OR MIT, no build script, no unsafe), and
`rustversion` 1.0.22 (MIT OR Apache-2.0, proc-macro, no build script, no
unsafe code). Licence texts are in `LICENSES/Apache-2.0.txt`,
`LICENSES/BSL-1.0.txt`, and `LICENSES/MIT.txt`, with the notice in
`THIRD_PARTY_NOTICES.md`.

Native and wasm32 probe hashes (FNV-1a over vertex coordinate bits and
triangle indices) are identical for all 30 probe pair/operation results
(10 pairs × union/difference/intersection, including the error sentinels):
the wrapper is deterministic single-threaded and uses the same `f64` path on
both targets. For example `two_boxes` union hashes to `7d79cd6b120d8c8b` on
both targets, and `inside` difference to `bbd61034f7e72f21` on both targets.

### WASM size on top of the lazy CAD split (TODO 741)

Measured in the actual `ares-wasm` release build on
`origin/w8/todo741-cad-slice1-1230` (baseline main file `ares_wasm_bg.wasm`
`21,131,906` bytes) with the wrapper reachable from one minimal wasm-bindgen
call (`boolean_pair` and `evaluate`; the page does not call it yet):
`ares_wasm_bg.wasm` is `22,156,385` bytes, `1,024,479` bytes over the split
baseline and `4,058,015` bytes below the `26,214,400`-byte per-file limit.
The build used the release command (`CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1`,
`RUSTFLAGS="-C target-feature=+simd128"`, `--target wasm32-unknown-unknown
--release`, then `wasm-bindgen --target web --omit-default-module-path`).

### Cases where the original gizmo gives a wrong solid

These are the cases measured by the probe where mcut (`MeshBoolean::mcut::
make_boolean`, the gizmo engine) differs materially from the exact solid.

| Operation | Original (mcut gizmo) | Exact (CGAL / manifold-rust Auto) |
| --- | --- | --- |
| Union, inner solid completely inside outer | `1064` (both shells) | `1000` |
| Difference, inner solid completely inside outer | `1000` (inner left) | `936` |
| Intersection, inner solid completely inside outer | empty / error | `64` |
| Union, closed self-intersecting input | `18.125` | `15.375` (robust engine; CGAL rejects) |
| Difference, closed self-intersecting input | `14.125` | `13.375` (robust engine; CGAL rejects) |
| Intersection, closed self-intersecting input | `1.875` | `1.625` (robust engine; CGAL rejects) |
| Union, open mesh (missing face) | `1666.667` | not defined (CGAL refuses; wrapper `NotClosed`) |
| Difference, open mesh (missing face) | `666.667` | not defined (CGAL refuses; wrapper `NotClosed`) |
| Export/merge mcut, three parts `A + B - C` | `1055.002` | `936` |

Ordinary closed cases differ only by mcut's coplanar/general-position nudge
(e.g. `1720.046` vs `1720`, `1500.055` vs `1500`) and are not wrong solids;
the wrapper uses the exact result.

### User-approved divergence: one solid completely inside the other (2026-12-31)

Approved by the user on 2026-12-31: for the case where one part lies
completely inside the other and their surfaces do not cross, Ares gives the
mathematically right solid instead of the wrong 2.5.5 answer. For a 4 mm cube
inside a 10 mm cube: union volume `1000` (original `1064`), difference `936`
(original subtracts nothing and returns `1000`), intersection `64` (original
reports a failure). This divergence is limited to exactly this containment
case; every other case follows the original result. The public-API test
`containment_uses_the_exact_solid` in
`crates/ares-core/tests/mesh_boolean.rs` asserts these three volumes.

### User-approved divergence: a mirrored part (2027-01-01)

The real 2.5.5 window with two crossing boxes (base `[110,130] x [110,130] x
[0,10]`, overlay `[125,135] x [115,125] x [0,6]`), overlay part mirrored
along X (saved component transform determinant `-1`), gives wrong solids:

- **Union:** the result is inside out: Prepare reports `-299.995 mm^3`,
  `4.99991 x 10 x 6 mm`, 24 triangles, and the saved new part's signed mesh
  volume is `-299.9947356 mm^3` (the outside `5 x 10 x 6` fragment, not the
  `4300 mm^3` union). The Prepare view shows a tiny hollow/ghost box. The
  slicer still slices it to a solid `5 x 10 x 6` box.
- **Difference (Delete input on):** the result is a normal positive solid but
  only the overlap fragment: Prepare `300.005 mm^3`, saved signed mesh volume
  `+300.0052644 mm^3`, `5 x 10 x 6 mm` (not the `3700 mm^3` difference). It
  slices to that solid tiny box.

Evidence: the mirror screenshots (`union-prepare.png`, `union-preview.png`,
`difference-prepare.png`, `difference-preview.png`) and saved projects
(`mirrored.3mf`, `union-mirrored.3mf`, `difference-mirrored.3mf`,
`measurements.txt`) from the real 2.5.5 window.

The public-API test `one_mirrored_part_gives_the_same_solid_in_object_coordinates`
in `crates/ares-core/tests/mesh_boolean_mirror.rs` covers one mirrored part;
`both_mirrored_parts_give_the_same_solid_in_object_coordinates` and
`a_mirrored_instance_leaves_the_result_identical_in_object_coordinates` cover
both parts mirrored and a mirrored instance (with unmirrored parts); the
instance case gives the identical result in object coordinates.

The user decided on 2027-01-01 that Ares computes the right solids here: union 4300 mm³, difference 3700 mm³, intersection 300 mm³ for the boxes above. This is a user-approved, recorded divergence for an input with a mirrored matrix (one part, both parts, or the instance) only. Every other input stays compared with the original's result.

### User-approved divergence: an open input mesh (2027-01-01)

The original 2.5.5 gizmo accepts a mesh with a missing face and computes a
wrong solid (union `1666.667`, difference `666.667` instead of an error),
while the Ares engine reads it as `NotClosed` and the slice 2 action changes
nothing, adds no undo step, and answers with `Unable to perform boolean
operation on selected parts` (`MeshBooleanOutcome::Failed`).

The user decided on 2027-01-01 that Ares refuses here: the parts stay as they are, no undo step is added, and the message is `Unable to perform boolean operation on selected parts`. This is a user-approved, recorded divergence for an input mesh that is not closed only.

### Window runs for slice 2 (2026-12-31)

- Clicking the same part for Part 1 and then Part 2 in the 2.5.5 window does
  not destroy it: selecting the tool compares it with the source and resets
  Part 1, leaving Part 2 selected and the action disabled. The Ares action
  still refuses `source == tool` and changes nothing.
- One Union in the 2.5.5 window takes one undo step: the log shows only the
  `Mesh Boolean` snapshot and no `Delete part` snapshot; Ctrl+Z once restores
  both the source part and the tool part (the original model). The page takes
  one `Mesh Boolean` snapshot.
- After Union and Ctrl+Z the 2.5.5 window restores both parts but closes the
  Mesh Boolean tool (no panel; picture `real-window-undo.png`), so Ares closes
  the tool on undo and redo too.
