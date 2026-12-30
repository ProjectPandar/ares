# ARD-0143: STEP reader as a lazy WebAssembly module

## Decision

Move the STEP/CAD reader out of the main browser engine into a second
`ares_step_bg.wasm` that is fetched only when a STEP action starts. The main
engine keeps mesh import, project/plater state, flush and slicing; the second
module contains the cadmpeg reader, assembly/subset handling and tessellation.
Native builds keep the same code path through the shared `ares-cad` library, so
Tier 1 without a browser does not change.

Upstream boundary: `OrcaSlicer/src/libslic3r/Format/STEP.cpp` (`Step::load`,
`Step::mesh`, `getNamedSolids`, `get_triangle_num`), the STEP branch of
`OrcaSlicer.cpp` file loading and `Plater.cpp:9918-10510` geometry add, plus the
existing `StepMeshDialog` deflection/compound contract.

## Measured sizes

Both measurements use the chosen `wasm-release` profile (one codegen unit,
opt-level 3) after `wasm-bindgen`:

| Module | Bytes | Note |
|---|---:|---|
| main engine with STEP | 23,496,691 (B; final table-only build measured in Part 1) | current `ares_wasm_bg.wasm` |
| main engine without STEP functions | 19,397,453 | same tree, cadmpeg deps and STEP modules stubbed (B profile) |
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

## Boundary data and the one reader decision

The reader is a leaf crate `crates/ares-cad` with no dependency on `ares-core`.
It owns `step.rs`, `cad/{assembly,subset,tessellate}.rs`, `CadImportOptions`,
`NamedMesh`, the GLU port `geometry/tessellation/*` (moved, not copied), and a
small error type (`Empty`, `Invalid(String)`) with `From` into `SliceError` in
`ares-core`. `ares-core` depends on `ares-cad` always, uses the tessellator and
the types, and keeps `mesh_build` and `build_cad_volumes`; the native API, CLI
and all existing tests stay unchanged.

All five STEP entry points call one function in `ares-core`,
`read_step(bytes, options)`: `lib.rs::load_model`, `project/load.rs:69`,
`project_slice/option_stl.rs:111`, `project_slice/profile_entry.rs:120` and
`plater/cad.rs`. On native it calls `ares_cad`; under
`cfg(target_arch = "wasm32")` it returns `Invalid("STEP input is read by the
STEP module")`. No cargo feature in `ares-core` selects the reader: features
are unified through `ares-vgcode` and `ares-plugin-host`, so a feature could
bring cadmpeg back unnoticed. The wasm-bindgen exports live in `ares-cad`
behind a cargo feature `wasm-bridge`; only the second build
`cargo build -p ares-cad --features wasm-bridge` switches it on. `ares-core`
links the no-feature rlib; `ares-core` itself is compiled once for wasm32
(web-build runs the main and cad cargo calls against one target directory; the
two build timings are recorded in S2 and the main build must not grow by
minutes).

To keep `cadmpeg` out of the main artifact, S1 proves with the link map/name
section that no `cadmpeg` function remains in `ares_wasm_bg.wasm`. There is no
main-engine byte budget: the only build limit is the shared Cloudflare Pages
file limit (25 MiB). During S2 four cold-crate `opt-level = "s"` overrides
saved 157,607 bytes (21,128,899 to 20,971,292 bytes); because that is below
300,000 bytes they were removed again.

The lazy module returns named solids, as simple as possible for the first
slice:

- `names`: JSON array of strings in solid order.
- `points`: one `Float64Array` with nine numbers per triangle (three xyz
  vertices, `[[f64; 3]; 3]` order; 72 bytes per triangle).
- `triangles`: one `Uint32Array` with the triangle count per solid, in the same
  order as `names`.
- No index table: `mesh_build` merges points into vertices anyway and an index
  would be a second merge that has to stay bit-exact. `linear_deflection`,
  `angle_deflection` and `split_compound` are inputs; BOM/ISO-10303-21/name
  normalization moves with the reader. `ground_z` is not produced here:
  `mesh_build`, centering, grounding, `ProjectVolume` and
  `Project::from_cad_with_default_settings` stay in the main engine.
- One module instance is kept for the whole worker lifetime; do not drop and
  recreate it for large-file memory. A trap is the only reason to replace it.

Cost for a large STEP file: measured with the current engine, `cube.step`
(6,976 bytes) gives 43,780 triangles in 1.99 s CPU; `bear.step` (42,730 bytes)
gives 4,998 triangles in 1.11 s. Parsing and tessellation dominate. The cube's
boundary is 43,780 × 72 B ≈ 3.15 MB of `Float64Array` plus 16 B of counters;
a 1-million-triangle file is about 72 MB of JS points plus one copy into the
engine's linear memory (double peak allocation, roughly 10–20 ms copy). The
simple nine-number form is accepted for S1/S2; an index table can be revisited
only if large STEP memory measurements demand it.

## A trap in the STEP module must stay local

Today `workerCrash.ts` treats every `WebAssembly.RuntimeError` from the main
engine as fatal: `trapped(error)` sets the worker-global `crash`, posts
`{crash}`, `WorkerClient.#failAll` rejects all pending and future requests and
the app sets `engineCrash`, opening `EngineCrashDialog`; the open project is
lost with the engine. That path stays for the main engine.

Calls into the STEP instance are wrapped separately: a `RuntimeError` while
listing facet counts, reading solids or adding geometry is caught before
`trapped`, only that STEP instance is marked dead and its promise/instance
cache cleared, and the worker answers the STEP request with an ordinary
`ok: false` error line (`STEP reader failed: <message>`) without a `crash`
message. The existing `StepMeshDialog` preview error line or `loadError`
shows it; the current project, sessions and main engine stay intact, no crash
dialog opens, and the next STEP action creates a fresh instance (reusing the
already fetched bytes/compiled `WebAssembly.Module`, without redownloading if
available). The test for S2 injects a trap in the STEP probe (`panic-probe`
style export or a crafted STEP that traps), checks the one-line error and
untouched project, then retries a valid STEP and checks a new instance
succeeds.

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
  cache key and manifest add `crates/ares-cad/**` and the second wasm output.
  The probe build builds both the main engine with `--features panic-probe`
  and the STEP module with `--features wasm-bridge,trap-probe` into
  `target/web-e2e/panic-probe`; the STEP test serves the probe
  `ares_step_bg.wasm` with `page.route`. The shipped reader compiles the
  trap marker only under `trap-probe`, so a normal command line has no test
  hook.

## Crate layout and build

Add `crates/ares-cad` as a workspace member (AGENTS.md active list gets one
sentence stating the reason): it is the leaf boundary that keeps
`cadmpeg-codec-step`, `cadmpeg-core`, `cadmpeg-ir`, `cadmpeg-tessellate` and
`encoding_rs` out of the main wasm artifact while sharing the reader, GLU
tessellation and boundary types with `ares-core` and native `ares-cli`.
`ares-core` keeps the volume/project builder and exposes the one `read_step`
decision; `ares-wasm` gains no cadmpeg dependency; `ares-cad`'s
`#[wasm_bindgen]` exports are compiled only with `--features wasm-bridge`.
The web build calls `cargo build -p ares-wasm --profile wasm-release` and
`cargo build -p ares-cad --features wasm-bridge --profile wasm-release`, then
`wasm-bindgen` for both into `src/wasm`; `ares-core` is compiled only once.
`run-web-build.sh` scans both wasm outputs and `app/dist` with the shared
Pages-size checker; the artifact cache key and manifest add
`crates/ares-cad/**` and the second wasm. The probe build builds the main
engine with `--features panic-probe` and the STEP module with
`--features wasm-bridge,trap-probe`; the STEP test serves the probe wasm via
`page.route`. S2 records the main and cad cargo build times on four CPUs.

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

## S2 measurements

Measured on four CPUs sharing one target directory:

- Clean `cargo build -p ares-wasm --target wasm32-unknown-unknown --profile wasm-release`: 2132 s.
- Clean `cargo build -p ares-cad --features wasm-bridge --target wasm32-unknown-unknown --profile wasm-release`: 933 s.
- Packed main engine `ares_wasm_bg.wasm`: 21,131,906 bytes.
- Lazy STEP module `ares_step_bg.wasm`: 4,258,664 bytes.
- The four cold-crate `opt-level = "s"` overrides saved 157,607 bytes (below the 300,000-byte threshold), so they were removed; the main engine is checked only by the shared 25 MiB Pages limit.

### Saved-project proof

The six SHA-256 values below were the temporary proof for S2 against the
engine before S2 (`fa130cc3a9`, native `PlaterSession::load_step` plus
`save_project_with_pictures(None)`). They were removed from the Playwright
suite because a saved project changes with every version or metadata edit;
the test now checks the page's object list, saved part names and the dialog
facet count through the page.

- `cube.step` default: `b2e0362bbe1ef28c1f90207d50e4029ec26ebf371dc0d89ef6ba41aefdd1007b`
- `cube.step` changed deflection (0.02 / 0.3): `41962633f1a62823af2593ef9ee08a2cfb3525b8614d7f062926b0f50ef8027d`
- `assembly.step` (3-solid ASCII names) default: `d7a977fb6baf6cae6ff8aa23f15214760457bbdd44f18af8b384ad1cebe139ae`
- `assembly.step` changed: `d7a977fb6baf6cae6ff8aa23f15214760457bbdd44f18af8b384ad1cebe139ae`
- `utf8_part_names.step` default: `e4a36c9c05a0513558adb40df7e93dfc9ffc72e11ad70db6d8bb65dfc46e6f1c`
- `utf8_part_names.step` changed: `e4a36c9c05a0513558adb40df7e93dfc9ffc72e11ad70db6d8bb65dfc46e6f1c`

