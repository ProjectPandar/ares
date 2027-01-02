# Slice speed against OrcaSlicer 2.5.5

Base: `origin/coord/batch10c-1230` (`b81a377422`). Ares is the release CLI of
that branch; the original is `orca-official-255` (v2.5.5, `3c88cf761ea1`).
Both run the same command line from the same directory:

```
taskset -c <24 | 24,25,26,27> <binary> --no-check --slice 0 --outputdir <out> <project.3mf>
```

`--no-check` is needed for the four-filament and OrcaSliced projects, whose
original path-conflict check refuses them; it is used for every project and
both programs. CPU is user+sys from `wait4`; peak memory is max RSS; each
number is the median of 3 alternating runs (Ares, original, Ares, original,
Ares, original). Host load was high, so wall times have visible variance.

## Projects

The twelve projects are built in the evidence directory from the named
OrcaSlicer handy model and the settings of the named `tests/parity` fixture
(except OrcaSliced, which keeps its model/model_settings and takes the X2D
settings from `validation/print-bed-multi-used.3mf`):

| project | geometry | settings source |
|---|---|---|
| benchy | `3DBenchy.drc` | `staggered-inner-seams` |
| bunny | `Stanford_Bunny.drc` | `staggered-inner-seams` |
| orca-sliced | `OrcaSliced.3mf` model | `validation/print-bed-multi-used` |
| twenty | 20 `cube10` copies on one plate | `staggered-inner-seams` |
| tree | benchy | `tree-support-interface-ironing/witness` (tree(auto)) |
| normal | benchy | `preheat-cooling-temperature/raft-support` (normal(auto)) |
| arachne | benchy | `wall-generator-arachne` (`arachne`) |
| gyroid | benchy | `gyroid-standard-boundary-waves/paired-cylinders` |
| lightning | benchy | `lightning-initial-overhang-join/positive` |
| four-filaments | 4 `ksr_fdmtest_v4.drc` copies | `h2c_auto_flush_h2c_four_flush_split_defined_xy` |
| fuzzy | `ksr_fdmtest_v4.drc` | `fuzzy-allwalls-rng-order/allwalls` |
| spiral | cylinder | `spiral-vase-witness/by-object-two-regions` |

## CLI results

Wall / CPU seconds and peak RSS MiB; ratio is Ares/original for wall.

| project | 1-core wall A / O | ratio | 1-core CPU A / O | 1-core RSS A / O | 4-core wall A / O | ratio | 4-core CPU A / O | 4-core RSS A / O |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| arachne | 13.94 / 23.60 | 0.59 | 13.60 / 22.68 | 176 / 377 | 5.69 / 7.20 | 0.79 | 11.48 / 18.29 | 189 / 389 |
| benchy | 9.01 / 14.55 | 0.62 | 8.87 / 14.29 | 188 / 366 | 4.94 / 6.92 | 0.71 | 9.25 / 16.13 | 204 / 385 |
| bunny | 23.72 / 30.93 | 0.77 | 23.32 / 30.35 | 350 / 612 | 8.29 / 10.39 | 0.80 | 23.08 / 32.12 | 360 / 626 |
| four-filaments | 18.12 / 41.31 | 0.44 | 17.84 / 40.51 | 443 / 575 | 9.94 / 17.38 | 0.57 | 23.24 / 47.09 | 474 / 592 |
| fuzzy | 11.12 / 24.36 | 0.46 | 10.89 / 20.64 | 229 / 409 | 8.30 / 9.93 | 0.84 | 13.66 / 19.87 | 234 / 426 |
| gyroid | 6.23 / 10.52 | 0.59 | 5.51 / 10.35 | 182 / 314 | 4.04 / 5.24 | 0.77 | 5.55 / 11.10 | 196 / 334 |
| lightning | 7.84 / 13.57 | 0.58 | 7.71 / 11.86 | 188 / 319 | 5.01 / 5.86 | 0.85 | 8.35 / 13.48 | 205 / 340 |
| normal | 11.29 / 18.30 | 0.62 | 11.11 / 17.83 | 215 / 390 | 6.18 / 7.27 | 0.85 | 10.71 / 17.80 | 232 / 401 |
| orca-sliced | 33.06 / 72.43 | 0.46 | 32.55 / 70.96 | 392 / 503 | 14.34 / 22.90 | 0.63 | 36.50 / 74.14 | 422 / 523 |
| spiral | 0.95 / 4.99 | 0.19 | 0.94 / 4.70 | 136 / 285 | 0.82 / 2.12 | 0.39 | 0.99 / 5.51 | 136 / 291 |
| tree | 13.90 / 21.58 | 0.64 | 13.57 / 20.98 | 211 / 394 | 8.92 / 9.97 | 0.89 | 19.11 / 25.48 | 221 / 433 |
| twenty | 2.01 / 3.89 | 0.52 | 1.96 / 3.81 | 141 / 310 | 1.16 / 2.49 | 0.47 | 1.96 / 4.12 | 146 / 313 |

No CLI project needs more than 1.2 times the original: Ares is faster in wall
and CPU time on all twelve, at both 1 and 4 cores, and uses less peak memory.
The closest ratios are tree at 4 cores (0.89), normal/lightning (0.85) and
fuzzy (0.84).

## Browser engine

Four projects were sliced through the current WASM engine in Chromium
(`sliceProjectPlateProcessedWithCatalog`, one fresh page per project, 3 runs
each, slice call timed from fetch completion to returned output including the
engine's viewer buffers; WASM high-water is the linear-memory size):

| project | browser slice ms (3 runs) | median ms | vs Ares CLI 1-core | vs Ares CLI 4-core | vs 2.5.5 1-core | vs 2.5.5 4-core | WASM high-water |
|---|---:|---:|---:|---:|---:|---:|---:|
| benchy | 14264, 11340, 11547 | 11547 | 1.28x | 2.34x | 0.79x | 1.67x | 193.6 MB |
| bunny | 37573, 33893, 30980 | 33893 | 1.43x | 4.09x | 1.10x | 3.26x | 675.7 MB |
| tree | 22863, 18759, 18042 | 18759 | 1.35x | 2.10x | 0.87x | 1.88x | 267.8 MB |
| normal | 14796, 16635, 11581 | 14796 | 1.31x | 2.39x | 0.81x | 2.04x | 247.7 MB |

The browser is 1.3-1.4x slower than Ares CLI on one core and 2.1-4.1x slower
on four cores; against the original it is faster on one core except bunny
(1.10x), and slower on four cores (1.67-3.26x). WASM is single-threaded here
while the CLI uses threads at 4 cores; the engine also builds viewer buffers
in the same call.

After the seam BVH repair (the `f64` ray boxes above), browser slice time
median of 3 runs on CPUs 24-27 at load average 38-47 (the runs, ms): benchy
10.92 / 8.71 / 9.04 -> median 9.04 s (was 11.55 s before the repair); tree
19.02 / 18.22 / 18.82 -> median 18.82 s (was 18.76 s before the repair).
WASM high-water after the repair: benchy 193.6 MB, tree 265.7 MB; the rebuilt
engine file is 25,964,640 bytes. These are the baseline for the browser
threads prototype in `2026-12-31-browser-threads.md`.

## Profiles (release with debug symbols, `perf record -e cycles:u -F 99`)

Since no CLI project exceeds 1.2x, the profiles below cover the four browser
projects (the cases above 1.2x at four cores) and the largest absolute CLI
project, OrcaSliced. Top three self functions, with the hottest source lines
and the original code at the same place:

| project | function (self) | Ares file:line | original 2.5.5 place |
|---|---|---|---|
| benchy | `ClipperBase::execute_internal` 13.1% | `transform_paths.rs:43` (`nearbyint_f64_two52`), `intersections.rs:79`, `add_local_max_poly.rs:212` | Clipper2 `clipper.engine.cpp:2129 ExecuteInternal`; `top_x` at `:127` uses `std::nearbyint` |
| benchy | `seam_placement::spatial::bvh::ray::conservative_near` 9.6% | `ray.rs:141` (inlined; `f64.rs:1651` 1.2%) | `AABBTreeIndirect::intersect_ray_first_hit` (`SeamPlacer.cpp:213`) |
| benchy | `GlobalVisibility::from_mesh` closure 5.5% | `ray.rs:67` (`exact_near`), `bvh.rs:227` | `raycast_visibility` (`SeamPlacer.cpp:159-219`) |
| bunny | `ClipperBase::execute_internal` 16.2% | `transform_paths.rs:43`, `f64.rs:1651`, `index.rs:238`, `is_odd.rs:53` | Clipper2 `ExecuteInternal` / `top_x` |
| bunny | `ClipperBase::update_edge_into_ael` 4.8% | `is_odd.rs:76` (`set_dx`/`get_dx`) | Clipper2 `AddEdgeToAEL` (`clipper.engine.cpp`) |
| bunny | `ScanlineHeap::pop_unique` 3.5% | `scanline_heap.rs` | Clipper2 `ClipperBase::PopScanline` |
| tree | `ClipperBase::execute_internal` 30.1% | `transform_paths.rs:43` 3.2%, `is_odd.rs:53` 2.9%, `intersections.rs:79` 2.3% | Clipper2 `ExecuteInternal` / `top_x` |
| tree | `seam_placement::spatial::bvh::ray::conservative_near` 7.3% | `ray.rs:141` | `AABBTreeIndirect::intersect_ray_first_hit` |
| tree | `GlobalVisibility::from_mesh` closure 4.9% | `ray.rs:67`, `bvh.rs:227` | `raycast_visibility` (`SeamPlacer.cpp`) |
| normal | `ClipperBase::execute_internal` 21.0% | `transform_paths.rs:43`, `is_odd.rs:53`, `intersections.rs:79` | Clipper2 `ExecuteInternal` / `top_x` |
| normal | `conservative_near` 6.6% | `ray.rs:141` | `AABBTreeIndirect::intersect_ray_first_hit` |
| normal | `GlobalVisibility::from_mesh` closure 5.8% | `ray.rs:67` | `raycast_visibility` (`SeamPlacer.cpp`) |
| orca-sliced | `motion::arc::circle::fit_circle` 27.1% | `circle.rs:139` 9.2%, `f64.rs:1651` 3.4%, `circle.rs:170` 2.3%, `circle.rs:163` 2.1% | `Circle::try_create_circle` / `get_deviation_sum_squared` (`Circle.cpp:18-198`) |
| orca-sliced | `seam_placement::spatial::bvh::ray::conservative_near` 7.5% | `ray.rs:141` | `AABBTreeIndirect::intersect_ray_first_hit` |
| orca-sliced | `ClipperBase::execute_internal` 7.0% | `transform_paths.rs:43`, `intersections.rs:79` | Clipper2 `ExecuteInternal` |

### Causes, best gain first

1. **Clipper2 sweep-line (`execute_internal`).** The largest shared cost:
   13-30% on benchy, bunny, tree, normal and 7% on OrcaSliced. Its hottest
   lines are `nearbyint_f64_two52` called from `top_x` (`is_odd.rs:53`) and
   `get_closest_point_on_segment` (`transform_paths.rs:43`), followed by the
   SEL merge comparison (`intersections.rs:79`). The original calls
   `std::nearbyint` in `top_x` (`clipper.engine.cpp:127`); the Rust port uses
   the `2^52` formula on baseline x86_64 because SSE4.1 is not in the default
   target features. Other small costs are the AEL update and the scanline heap.
2. **Seam visibility ray casting (`conservative_near`, `exact_near`,
   `GlobalVisibility::from_mesh`).** 12-17% combined on tree/four-filaments and
   ~15% on benchy. Ares uses its own `TriangleBvh` and double-precision slab
   tests; the original uses `AABBTreeIndirect::intersect_ray_first_hit` inside
   `raycast_visibility` (`SeamPlacer.cpp:159-219`). The port spends its time in
   the inlined slab arithmetic (`ray.rs:141`) and per-triangle `exact_near`.
3. **Arc fitting (`fit_circle`).** 27% of OrcaSliced; the hot lines are the
   `sqrt` and perpendicular-point distance loops (`circle.rs:139/170/163`).
   The original has the same algorithm in `Circle.cpp:18-198`, so this is
   arithmetic-bound rather than a different algorithm.
4. **Other Clipper2 costs.** `update_edge_into_ael` (2.4-4.8%), `clean_collinear`
   (1.3-2.2%), `ScanlineHeap::pop_unique` (1.5-3.5%) and allocator traffic
   (`_int_malloc` 1.4-3.6%). They follow the original Clipper2 code.

## Repair: exact `f64` ray boxes in the seam BVH

The largest individual hotspot in the four browser projects after Clipper2 is
the seam-visibility BVH (cause 2). `Node` and `BvhTriangle` kept their boxes as
`f32` and every ray test converted the six coordinates back to `f64`; the node
test also added a `64 * EPSILON` margin because the converted box could round
differently from a contained triangle's box. `RayBounds` now stores the exact
`f64` copy of each `f32` box once at tree build time (the SAH build and the
radius queries keep the original `f32` boxes). Node and triangle tests read the
stored `f64` values directly, and the node test no longer needs the rounding
margin: the `f64` node box is the exact union of the contained triangles'
boxes, and the same slab arithmetic is used for both, so the node interval
contains every contained triangle's interval. The zero-direction NaN handling
and the existing nearest-hit ordering/pruning are unchanged.

G-code is byte-identical to the base binary on all 12 projects (SHA-256 of
`plate_1.gcode` compared after a full slice of every project).

Before/after median of 3 alternating runs, same binary except the change:

| project | cores | wall before / after | delta | CPU before / after | delta | peak RSS before / after |
|---|---:|---:|---:|---:|---:|---:|
| tree | 1 | 13.64 / 12.68 s | -7.1% | 13.45 / 12.50 s | -7.0% | 208.9 / 208.8 MiB |
| benchy | 1 | 8.17 / 8.09 s | -1.0% | 8.05 / 7.97 s | -1.0% | 185.6 / 185.9 MiB |
| normal | 1 | 9.15 / 9.11 s | -0.5% | 9.04 / 9.00 s | -0.5% | 214.6 / 215.4 MiB |
| tree | 4 | 7.00 / 6.90 s | -1.4% | 15.63 / 15.24 s | -2.5% | 219.0 / 224.0 MiB |

Tree, which spends the largest share of time in seam visibility, gains 7% on
one core; the other projects gain less because their time is dominated by
Clipper2 and arc fitting. Parity tests touching seam visibility pass in both
the official and seeded lanes.
