# CLI `--inspect-mesh` action

## Owning upstream boundary

This slice follows OrcaSlicer v2.5.0 at commit `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

The CLI admission boundary is `src/OrcaSlicer.cpp:1404–1424`:

- `--inspect-mesh` is a terminal action. The compatible action set is the inspection action itself plus `uptodate`, `load_defaultfila`, `min_save`, `mtcpp`, `mstpp`, `no_check`, `normative_check`, and `pipe`.
- Every other action is rejected before model work. The diagnostic is `--inspect-mesh cannot be combined with --<action>`. The branch records `CLI_INVALID_PARAMS` and terminates.
- An invocation with no input file and no `load_assemble_list` is rejected with `--inspect-mesh needs an input file or --load-assemble-list`, using the same structured error path.

The action boundary is `src/OrcaSlicer.cpp:6341–6363`. After input loading, Orca adds default instances for every model, calls `Slic3r::MeshInspect::inspect_to_json(model, m_input_files, stdout)`, flushes stdout, stops the Linux status callback, removes temporary backup paths, records `CLI_SUCCESS`, and returns success. It does not use `flush_and_exit`, because that path writes non-JSON text to stdout.

The CLI codes are defined by `src/libslic3r/Utils.hpp:42–47`: `CLI_SUCCESS` is `0` and `CLI_INVALID_PARAMS` is `-2`. The generic messages are owned by `src/OrcaSlicer.cpp:193–202`.

## JSON contract

`src/slic3r/Utils/MeshInspect.hpp:14–18` defines `MeshInspect::inspect_to_json` as a summary of every object in the merged model, all input source paths, object bounds, and the faces available to the lay-on-face operation. The default face limit is eight, and the candidates are ordered largest first by the upstream lay-on-face routine.

`src/slic3r/Utils/MeshInspect.cpp` is the producer:

- `:23–28` serializes each three-dimensional value as `[x, y, z]` and each bounding box as `{ "min": [...], "max": [...], "size": [...] }`.
- `:30–37` appends one object with fields in this order: `name`, `triangle_count`, `instance_count`, and `bbox_object`.
- `:38–49` handles an object with instances. It computes lay-on-face candidates using the first instance's transform without its offset, then appends `bbox_world`, `instance_offset`, `plane_count`, and `planes` in that order. The candidate list is capped at eight entries.
- `:41–44` emits each plane with fields in this order: `normal`, `area_mm2`, and `center`. `area_mm2` is rounded as `round(area * 1000) / 1000` before serialization.
- `:53–60` emits the root fields in this order: `sources`, `note`, and `objects`. The note defines millimetre units, object-coordinate bounds/normals/centres, and instance-0 world-coordinate bounds.
- `:61–63` pretty-prints with two-space indentation, appends one newline, and replaces invalid UTF-8 in object names and paths with U+FFFD rather than failing serialization.

The complete contract includes field presence, insertion order, number rounding, plane truncation and ordering, coordinate frame, source-path propagation, pretty-printing, newline termination, and invalid-UTF-8 handling. A semantic JSON comparison alone is insufficient for the byte-oriented CLI output contract.

## Shared plane arithmetic

- **Center.** `src/libslic3r/LayOnFace.cpp:108–118,152–153` rounds the XY normalization factor to float, applies its inverse after building the 2D hull, and sums the resulting vertices in hull order before applying the inverse plane and instance transforms. `src/libslic3r/Geometry/ConvexHull.cpp:50–105` orders by floating-point XY and uses scaled integer orientation. Ares `lay_on_face_planes` (`crates/ares-core/src/plater/lay_on_face.rs:60–81`) keeps the scale in double and divides by it per vertex. Its `convex_hull_2d` (`:185–209`) uses a floating-point turn test, which can change the vertices passed to `centroid` (`:234–243`).
- **Hull order prerequisite.** `src/libslic3r/LayOnFace.cpp:38–77` uses the first hull facet in each plane. Ares takes that facet from its independent `convex_hull_3d` (`crates/ares-core/src/geometry/quickhull.rs:169–179`). Different triangles and cyclic corner orders change normal components and zero signs even when both implementations use the same float calculation. Exact inspect output depends on matching the upstream triangulated hull and its order.

Verify inspect-mesh, ground-face, and lay-on-face/orient consumers in both parity lanes because they share these plane values.


## Block-form inverse in the normal matrix

Two upstream sites take the inverse through a runtime-sized block expression on the 4x4 instance matrix, `matrix().block(0, 0, 3, 3).inverse()`: the plane listing (`src/libslic3r/LayOnFace.cpp:93`) and the lay-on-face rotation (`src/libslic3r/LayOnFace.cpp:219`). A runtime-sized `Block<Matrix4d, -1, -1>` has compile-time size `Dynamic`, so Eigen 5.0.1 (`deps/build/OrcaSlicer_dep/usr/local/include/eigen3/Eigen/Version`, 5.0.1-dev) does not select the fixed-size cofactor specialization: `Assignment<Dst, Inverse<Xpr>>` (`Eigen/src/LU/InverseImpl.h:236–257`) keeps the block by reference (`nested_eval` for `Block<Matrix4d, 3, 3, false>`) and `compute_inverse` falls to the general case (`Eigen/src/LU/InverseImpl.h:26–29`), `matrix.partialPivLu().inverse()`. That is an unblocked partial-pivot LU (`Eigen/src/LU/PartialPivLU.h`, `partial_lu_impl::unblocked_lu` for size 3 after evaluation to the plain 3x3, then `Solve` via permutation, unit-lower solve, and upper solve in `_solve_impl`).

Measured on the bundled headers, this path's inverse entries differ by 1 ulp from the fixed-size cofactor reciprocal form on some rotations (determinant and cofactors themselves are bit-identical; the triangular solves round differently), which propagates into `planes[].center`. The plain-matrix cofactor form remains correct where upstream inverts an already-materialized `Matrix3d` (for example `Transform::inverse()` through `linear().inverse()`, `Eigen/src/Geometry/Transform.h:1178–1180`, used for the center back-transforms at `LayOnFace.cpp:153`).

Accordingly, Ares keeps both forms and maps them per call site: the normal-matrix sites above use a block-inverse port (partial-pivot LU plus triangular solves in Eigen's operation order), while the center back-transforms keep the existing plain reciprocal inverse. No other call site changes. The end-to-end witness for this path is the loaded two-STL `--inspect-mesh` case compared against runtime Native in both lanes (see Witnesses); no Native bit pattern is committed.


## Rust destination boundary

The JSON producer belongs in `ares-cli`: the upstream producer is under `src/slic3r/Utils`, a CLI-adapter utility boundary, rather than a `libslic3r` core concept. The CLI action owns argument parsing, action ordering, input loading, stdout serialization, result reporting, and process-facing exit behavior.

Reuse existing `ares-core` APIs for the geometry and model data:

- `crates/ares-core/src/plater/lay_on_face.rs:9–92` already exposes `LayOnFacePlane` and `lay_on_face_planes`.
- `crates/ares-core/src/plater/selection.rs:83–194` already computes transformed instance bounds and world box values.
- Existing project and STL loading paths provide the merged object, raw vertices/facets, instances, transforms, and input sources used by the CLI adapter.

Add a core API only when one of those existing boundaries cannot expose a concept required by the cited upstream contract. Such an addition must cite the missing `libslic3r` concept and remain a platform-neutral data operation. Do not add JSON formatting, process exits, filesystem behavior, or terminal output to `ares-core`.

## Included behavior

1. Add the `--inspect-mesh` action to the CLI adapter and route it before slicing while preserving the upstream action ordering.
2. Produce the complete upstream JSON contract for a simple STL, a saved 3MF, and a multi-object 3MF, including source paths, object fields, bounding boxes, instance data, lay-on-face candidates, number formatting, and invalid-UTF-8 handling.
3. Preserve the two admission rejections: an incompatible action such as `--slice`, and an invocation with neither input files nor `--load-assemble-list`. Both use `CLI_INVALID_PARAMS` (`-2`, status `254` on Unix), the upstream diagnostic, structured result reporting, and no slice products.
4. Keep stdout JSON-only on a successful inspection. Do not route successful inspection through the ordinary slicing completion message.
5. Compare Native and Ares in the official and seeded lanes for every focused witness. Successful stdout is compared byte-for-byte and repeated successful runs must be deterministic.

## Multiple input files

The admission boundary above (`OrcaSlicer.cpp:1404–1424`) rejects only incompatible actions and the no-input case; it imposes no single-input limit. Every positional input is loaded (`OrcaSlicer.cpp:1724`), and when more than one model was loaded they are merged into one model before transforms and arrange run (`OrcaSlicer.cpp:4040–4055`): a fresh model copies each source model's objects in order and gains default instances. The action then reports that one merged model with `sources` set to the full input list in argument order (`OrcaSlicer.cpp:6341–6363`, `MeshInspect.cpp:53–60`).

The `objects` order in the merged model is therefore not argument order. The arrange that runs before the action assigns each packed item a sequential id in packing order: the selection sorts items with the arrange sort function (`Arrange.cpp:981–994`, reached through `Arrange.cpp:467–481` and `:1312–1337`; in the non-sequential case, priority, then bed temperature, then extruder, then footprint area descending) and numbers each successful pack in that order (`libnest2d/selections/firstfit.hpp:85,159`). The write-back carries the new id to each arrange polygon (`Arrange.cpp:1335`), applying it sets the instance arrange order (`ModelArrange.cpp:115–122`, `ModelArrange.hpp:87–91`), and the plate rebuild sorts the model's objects by their first instance's arrange order (`PartPlate.cpp:8380–8381`). The merged-model merge and the arrange-order sort are both `libslic3r`/plater concepts, so the merge belongs in `ares-core` as a platform-neutral API (the `OrcaSlicer.cpp:4040–4055` port); `ares-cli` only reads the input files, calls the merge, arranges through the existing core arrange, and serializes. Ares already ports the arrange-order rebuild (`crates/ares-core/src/plater/arrange_job/finalize.rs`, `rebuild_plates_after_arrangement`), so the merged project's object order after arrange must match without adapter-side sorting.

This slice covers multiple `.stl` inputs. Mixed input kinds and multiple saved projects keep the existing single-input diagnostics until Native witnesses define their merged behavior.

## Loaded presets on this action

`--load-settings` and `--load-filaments` are defined (`PrintConfig.cpp:13072,13078`), are not in this action's compatible set, and are not rejected by upstream either: upstream applies them before any action dispatch (`OrcaSlicer.cpp:1373,1381` reads them; `:2277–2368` loads each settings file by type into the pending printer/process config, `:2369–2480` does the same for filaments), so the arrange that precedes the action uses the loaded printer's bed (`get_bed_shape`, `OrcaSlicer.cpp:4898`; `get_shrink_bedpts` at `:5514,5989`). Preset load failures exit before dispatch with the preset error code.

The composition path is the direct-STL slice route's (single preset merge, `OrcaSlicer.cpp:1953–3495`): the CLI reads the preset files and builds the loaded preset sources, one core loader composes the project settings from them, and the existing arrange consumes the composed config for bed shape and exclusions. There is no inspect-specific bed or preset code, and a single core loader serves both one and several STL inputs (merged as in the multiple-inputs section above). When neither flag is given the composed settings are the defaults and output is unchanged. No-load and loaded runs must be byte-compared against Native in both lanes.

Deferred: loose system-preset bundle resolution and invalid-preset error parity, `--uptodate-settings`/`--uptodate-filaments` on this action, and loaded presets on the saved-3MF route.

## Deferred behavior

`--inspect-paint` is a separate action and remains deferred. The `--load-assemble-list` input route remains deferred; the no-input rejection is included, but this slice does not add assembly-list loading. Mixed-kind and multiple saved-project `--inspect-mesh` invocations remain deferred as above. Slicing, exporting, model repair policy, new lay-on-face geometry, and unrelated action compatibility are unchanged.

## Witnesses and verification

Use these repository inputs without committing Native output:

- `tests/parity/cube10.stl`: one-object STL success, including the complete JSON field and number contract.
- `tests/parity/classic-layer-id/m-later-owner.3mf`: one-object saved-3MF success and source-path preservation.
- `tests/parity/sequential-incoming-tool-prime/two-boxes.3mf`: multi-object saved-3MF success, object ordering, per-object bounds, and per-object candidate lists.
- `tests/parity/cube10.stl` with `tests/parity/irregular-tetrahedron.stl`: two-input STL success — one merged JSON document, `sources` in argument order, objects in arrange order, per-object bounds and candidate lists.
- The same two inputs in reverse argument order: `sources` follows the argument order while `objects` keeps the arrange order.
- `tests/parity/cube10.stl`, `tests/parity/cube08.stl`, and `tests/parity/irregular-tetrahedron.stl`: three-input success confirming the arrange-order rule across three distinct footprint areas.
- `cube10.stl` with the `tests/parity/cli-explicit-machine-limits` preset files (machine and process via `--load-settings`, filament via `--load-filaments`): loaded-bed single-input success.
- `tests/parity/cube10.stl` and `tests/parity/irregular-tetrahedron.stl` with the same preset files: loaded-bed two-input success.
- The same two shapes with the `tests/parity/direct-stl-process-compatibility` preset files, single and two-input: a second loaded bed (250x220) confirming the placement follows the loaded `printable_area`.
- `cube10.stl` with `--inspect-mesh --slice 1`: incompatible-action rejection.
- `--inspect-mesh` without an input file: missing-input rejection and the explicit `--load-assemble-list` diagnostic.

For each lane, capture process status, stdout, stderr, structured result JSON, and output inventory. Require successful inspection to return `0`, write `result.json.return_code = 0`, and produce no G-code. Require both rejection witnesses to return the signed upstream `-2` behavior and produce no slice product. Preserve the full JSON bytes for the STL, saved 3MF, and multi-object witnesses; compare repeated runs and the two Native lanes before comparing Ares.

## Size and implementation constraints

This is a medium CLI-adapter slice. Reusing the existing model, bounds, transforms, and lay-on-face APIs should keep the new producer and adapter plumbing near 150–250 Rust lines, plus focused CLI E2E coverage. A small additional adapter of roughly 50–100 lines is acceptable only if existing loaders do not expose merged object metadata or source paths at the action boundary. No new geometry algorithm is part of this slice.

The implementation must remain source-cited to the upstream action and `MeshInspect` producer, keep the core free of CLI concerns, and avoid widening the action into inspect-paint or assembly-list support.
