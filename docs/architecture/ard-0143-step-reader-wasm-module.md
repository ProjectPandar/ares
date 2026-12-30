# ARD-0143: STEP reader as a lazy WebAssembly module

## Decision

Move the STEP/CAD reader out of the main browser engine into a second
`ares_step_bg.wasm` that is fetched only when a STEP action starts. The main
engine keeps mesh import, project/plater state, flush and slicing; the STEP
module contains the cadmpeg reader, assembly/subset handling and tessellation.
Native builds keep the same code path through a shared Rust library, so Tier 1
without a browser does not change.

Upstream boundary: `OrcaSlicer/src/libslic3r/Format/STEP.cpp` (`Step::load`,
`Step::mesh`, `getNamedSolids`, `get_triangle_num`), the STEP branch of
`OrcaSlicer.cpp` file loading and `Plater.cpp:9918-10510` geometry add, plus the
existing `StepMeshDialog` deflection/compound contract.

## Measured sizes

Both measurements use the chosen `wasm-release` profile (one codegen unit,
opt-level 3 everywhere except the cold reader crates) after `wasm-bindgen`:

| Module | Bytes | Note |
|---|---:|---|
| main engine with STEP (B) | 23,496,691 | current `ares_wasm_bg.wasm` |
| main engine without STEP functions | 19,397,453 | same tree, cadmpeg deps and STEP modules stubbed |
| saving in main engine | 4,099,238 | 17.4 % of the engine; includes `encoding_rs` tables |
| standalone STEP reader + tessellation draft | 4,205,768 | `ares-step-only`, opt 3, 16 units, LTO off, wasm-bindgen 0.2.121, unpinned transitive versions |

The STEP-only draft is larger than the main-engine saving because the second
module carries its own `core`/`alloc` monomorphizations and generic sorts; it
is a draft measurement, not the final crate profile. Even at 4.2 MB, initial
downloads fall from 23.50 MB to 19.40 MB for everyone who never opens STEP;
STEP users pay 19.40 MB first and about 4.1–4.2 MB later (total ≈23.5–23.6 MB,
about the same as today, but deferred and cacheable separately). With gzip
ratio about 35 %, the lazy module is roughly 1.4–1.5 MB over the wire.

## Every user of the STEP reader

- File pick and drag/drop: `TopBar.tsx` and `PlaterToolbar.tsx` accept
  `.step`/`.stp`; `state/actions.ts` detects the input; `StepMeshDialog.tsx`
  opens with deflection/compound controls.
- Dialog live facet count: `StepMeshDialog.tsx:58` calls
  `slicer.cadTriangleCount(file.bytes, …)`; worker protocol case
  `cadTriangleCount`; `crates/ares-wasm/src/lib.rs:53` and
  `ares-core::step_triangle_count` (`STEP.cpp:884-912`).
- Normal STEP import: `state/stepImport.ts` calls
  `slicer.createPlaterSessionFromStep`; worker cases `platerCreateFromStep` and
  `platerCreateFromStepWithProfiles`; `crates/ares-wasm/src/plater/step.rs`;
  `ares-core::step::load_step_project` /
  `PlaterSession::load_step_with_profiles` (`STEP.cpp` load + mesh).
- Scene loading: `crates/ares-wasm/src/scene.rs:159` (`loadScene` for a STEP
  input) and `crates/ares-wasm/src/plater.rs:233,236` route
  `InputFormat::Step` to `load_step`.
- Add STEP geometry to the open plater (W45 TODO 721): worker requests
  `readStepGeometry` / `readModelFileGeometry`, core
  `project/geometry_file.rs` and `PlaterSession.addGeometryFiles`. Only the
  reader boundary changes; object/volume creation stays in the main engine.
- Native Tier 1: `ares-cli` loads the same reader as a Rust library; the file
  format, options, validation and slice bytes stay unchanged.

## Boundary data

The lazy module returns named solids, not an Orca project:

- `names`: JSON array of strings in solid order.
- `points`: one flat `Float64Array` (x, y, z per vertex, 24 bytes/vertex).
- `triangles`: one flat `Uint32Array` (three vertex indices per triangle,
  12 bytes/triangle), with a `solid_offsets` `Uint32Array` giving point and
  triangle ranges per named solid (or one typed array per solid).
- `ground_z` is not produced by the module: `build_cad_volumes`,
  `mesh_build.rs`, centering, grounding, `ProjectVolume` and
  `Project::from_cad_with_default_settings` stay in the main engine. The engine
  reconstructs the same named triangle data from points/indices and runs the
  existing volume builder. `linear_deflection`, `angle_deflection` and
  `split_compound` are inputs; name normalization (`normalize_step_name`,
  UTF-8/BOM/ISO-10303-21 recovery) moves with the reader.

Cost for a large STEP file: measured with the current engine,
`cube.step` (6,976 bytes) gives 43,780 triangles in 1.99 s CPU; `bear.step`
(42,730 bytes) gives 4,998 triangles in 1.11 s; `utf8_part_names.step` gives 36
triangles in 0.60 s. Parsing and tessellation dominate. An indexed transfer of
the 43,780-triangle cube is about 1.1 MB (≈22k points × 24 B + 43,780 × 12 B);
a 1-million-triangle file is about 24 MB of typed arrays (assuming 0.5 M
vertices), plus roughly 10–20 ms of double copy through JS into the engine's
linear memory, and a second 24 MB peak browser allocation. The step module's
wasm memory stays allocated while the worker lives; large imports should drop
or recreate the module instance after the arrays are copied if the worker
keeps long sessions, at the cost of a second module compile on re-import.

## Loading and failure behaviour

- `AresSlicer` receives a second URL from the Vite build
  (`ares_step_bg-<content-hash>.wasm`, emitted as an asset next to the main
  wasm). The worker creates a cached `Promise<StepModule>` only when a STEP
  request arrives. STL/3MF/archive/plugin paths never load it.
- When a STEP file is selected or dropped, the dialog opens immediately and
  its facet-count area shows “Loading STEP reader…” with OK disabled until the
  module is ready and the first preview returns. The main engine and the
  current project stay interactive; cancel leaves the previous project intact.
- If the fetch/compile rejects (offline, blocked asset, truncated response),
  the dialog shows one error line (`STEP file reader could not be loaded: …`),
  leaves the current project untouched and clears the cached rejected promise
  so the next STEP action retries. It does not crash or replace the main
  engine.
- Second use in the same worker/Page reuses the same module instance and
  compiled wasm: `cadTriangleCount`, import, and `readStepGeometry` share it
  with no second download. New releases use a new content-hash URL; browser
  HTTP cache entries for old hashes remain immutable until normal eviction.
  The module is not preloaded and does not invalidate the main engine cache.
- `web-build` builds and `wasm-bindgen`s two modules and copies both into
  `web/packages/ares-wasm-js/src/wasm/`; the package exports the step asset URL
  and the worker receives it in `AresSlicer` options. `run-web-build.sh` scans
  both wasm outputs and `app/dist` with the single shared Pages-size checker.
  `_headers`/Vite keep long-lived hashed wasm caching; the web-build artifact
  cache key and manifest add `crates/ares-step/**` and the second wasm output.
  The panic-probe build remains main-engine-only; its worker receives the same
  step URL when a probe test needs STEP, otherwise no extra build.

## Crate layout and build

Add `crates/ares-step` as a workspace member with a stated reason: it is the
only dependency boundary that keeps `cadmpeg-codec-step`, `cadmpeg-core`,
`cadmpeg-ir`, `cadmpeg-tessellate` and `encoding_rs` out of the main wasm
artifact while letting `ares-cli` and `ares-core` native tests call the same
reader. It owns `step.rs`, `cad/{assembly,subset,tessellate}.rs` and the
wasm-bindgen export surface (feature `wasm-bridge` behind wasm32); `ares-core`
keeps `CadImportOptions`/`NamedMesh` boundary types, `mesh_build` and
`build_cad_volumes`, and drops the cadmpeg dependencies. `ares-cli` depends on
`ares-step` for native STEP loading; `ares-wasm` does not. The build script
runs `cargo build -p ares-wasm --profile wasm-release` and
`cargo build -p ares-step --profile wasm-release`; the step crate has its own
`wasm-release` package profile (cadmpeg stays at opt 3 for the STEP ≤5 %
rule). The extra build compiles cadmpeg for the step target instead of the
main target, so total Rust work is similar plus one wasm-bindgen pass and one
link; expect a modest web-build time increase (to be measured on 4 CPUs in the
implementation slice, bounded by the existing web-build budget).

## Other split candidates

- `ares-plugin-host` with `wasmparser`/`wasm-encoder` is about 0.54 MB of code
  plus 0.06 MB data; plugins are also optional and could become another lazy
  module, but the saving is eight times smaller than STEP and plugin load
  happens while slicing a project, so it is a later candidate.
- `encoding_rs` (131,580 data + ~46 KB code) is only used by
  `cadmpeg-codec-step`; moving STEP removes it from the main engine
  automatically, worth about 0.18 MB.
- `print_config_def.json.deflate` (73 KB), `standard_color_recipes` (12 KB
  compressed) and the option registry are needed by the initial UI/config
  exchange; splitting them would add a round trip before the app is usable for
  at most ~0.2 MB and is not recommended.
