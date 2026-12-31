# Browser threads prototype: cost table (point 1)

Branch `w30/todo791-browser-threads-1231`, from `17f3021ac9`. Prototype only:
no release code, no pinned toolchain change, no `.github` change.

## Recommendation

**Ship `wasm-opt -O3` first, then use one engine per plate for "Slice all"; do
not ship the shared-memory threaded engine yet.** `wasm-opt -O3` is an
independent, low-risk size win (6.1-6.3% raw wasm, 1.3-1.8% gzip, identical
G-code, no time change) and brings the threaded engine under the 25 MiB limit
(25.56 MB vs 26.21 MB) if it is ever adopted. One engine per plate gives the
"Slice all" path a large gain on the stable toolchain with the existing
engine A and no new wasm file; it is paid for in memory and repeated
project/catalog loading. Shared-memory threads help a single plate only
1.45-1.9x, need nightly `build-std`, and currently leave the engine hanging
forever when all pool threads panic.

| option | gain | build cost | release cost | memory cost | what breaks | order |
|---|---|---|---|---|---|---|
| `wasm-opt -O3` | 6.26% / 6.14% smaller raw wasm (A/D), 1.50% / 1.78% gzip; 0% time; identical G-code SHA-256 | add pinned binaryen 133 (nixpkgs) to devShell/CI image; one `wasm-opt` step in `build-wasm.mjs` after wasm-bindgen; no toolchain change | no runtime/code change; one build tool in CI | none | nothing observed; keep no `--fast-math` and keep SHA parity check | 1 |
| one engine per plate (Slice all) | last plate 56.4→22.8 s (2.5x) and 31.2 s (1.8x) for 4 equal plates (1/2/4 Workers); 46.4→32.0 s (1.4x) / 27.1 s (1.7x) for 4 different plates; first plate 7.4 s at 4 Workers vs 29.1 s at 1 on different plates | none: JS orchestration only, normal engine A, stable toolchain, no new wasm | new per-plate Worker dispatch, per-Worker project/catalog copies and result merge; single-plate path unchanged | wasm 369→1475 MB (equal) / 784→1678 MB (different) at 1→4 Workers; RSS 1.25 GB baseline →2.47/2.56 GB | no shared state; a Worker crash/panic is contained to its plate(s); cancel terminates Workers and rejects pending; page must load project + catalog per Worker (catalog 1.1-1.6 s, project 4.7 s equal / 1.7-2.1 s different; worker ready 3.1-6.6 s) | 2 |
| shared-memory threads (engine D) | 1.45-1.9x on 4 cores for a single engine (benchy 12.9→7.7 s, bunny 31.7→16.7 s, tree 20.8→14.2 s, normal 14.3→9.8 s) | nightly/`RUSTC_BOOTSTRAP=1` + `rust-src` + `-Zbuild-std`, wasm-bindgen-rayon 1.3.0, atomics/shared-memory linker flags; pinned toolchain change | second engine file (non-isolated/npm fallback) or replacing the engine and losing non-isolated users; worker `initThreadPool`; 27.24 MB > 25 MiB unless wasm-opt -O3 (25.56 MB) or TODO 741 | +5-10 MB wasm per engine; 46% waiting samples; +35% memory seen with the allocator experiment | panic in all 4 pool threads makes the next slice hang forever with no HardCrash; reload restores it but memory is freed only on reload; panic in one thread silently reduces the pool | 3 (after panic recovery and a toolchain decision) |


## 1. What the prototype needs: facts and sources

Each row is a finding with the source that establishes it: a repository file or
command run, or an upstream documentation page / source line. No estimates.

| Area | Finding | Source |
|---|---|---|
| Toolchain | Pinned toolchain is Rust 1.99.0 stable (`rustc 1.99.0 (b940084d7 2026-09-28)`), targets `wasm32-unknown-unknown` and `wasm32-wasip1` installed; `rust-src` is not installed. | `rust-toolchain.toml`; `rustc --version`; `rustup component list --installed` |
| Toolchain | `wasm32-unknown-unknown` std on stable is built without thread support and `std::thread::spawn` panics; atomics are not a default target feature, while `bulk-memory` is a default feature since Rust 1.87. | https://doc.rust-lang.org/nightly/rustc/platform-support/wasm32-unknown-unknown.html (read 2026-12-31) |
| Toolchain | `-Z build-std` is still an unstable Cargo flag: the stable Cargo 1.101 documentation requires a nightly Cargo and nightly rustc plus `rustup component add rust-src`; Rust 1.95 release notes only announce the future `build-std` project; no release note through 1.101 stabilizes it. | https://doc.rust-lang.org/stable/cargo/reference/unstable.html#build-std (read 2026-12-31); https://raw.githubusercontent.com/rust-lang/rust/stable/RELEASES.md (searched 2026-12-31) |
| Toolchain | On the pinned 1.99.0 stable, `cargo -Z build-std=std,panic_abort build --target wasm32-unknown-unknown -p ares-wasm` fails immediately: `the -Z flag is only accepted on the nightly channel of Cargo, but this is the stable channel` (rc 101). | Command run 2026-12-31, pinned worktree |
| Toolchain | With `RUSTC_BOOTSTRAP=1` the same pinned Cargo gets past the nightly gate and fails with `lib/rustlib/src/rust/library/Cargo.lock does not exist, ... try rustup component add rust-src`; so 1.99.0 needs both `rust-src` and the bootstrap/nightly switch. | Command run 2026-12-31, pinned worktree |
| Toolchain | `wasm-bindgen-rayon` (README of the maintained fork, crate 1.2) still says WebAssembly threads in Rust are nightly-only, recommends a fixed nightly (`nightly-2025-11-15` tested), `rust-src`, `--target web`, `-C target-feature=+atomics,+bulk-memory`, `-Z build-std=panic_abort,std`, and linker flags `--shared-memory`, `--max-memory=1073741824`, `--import-memory`, `--export=__wasm_init_tls`, `--export=__tls_size`, `--export=__tls_align`, `--export=__tls_base`. | https://github.com/RReverser/wasm-bindgen-rayon (`README.md`, read 2026-12-31) |
| Toolchain | The pinned `wasm32-unknown-unknown` target spec sets `"panic-strategy": "abort"`; current `build-wasm.mjs` sets only `-C target-feature=+simd128` and `-C link-arg=-zstack-size=4194304` (no shared-memory, max-memory or import-memory). | `RUSTC_BOOTSTRAP=1 rustc --print target-spec-json -Z unstable-options --target wasm32-unknown-unknown`; `web/packages/ares-wasm-js/scripts/build-wasm.mjs` |
| Pool (wasm-bindgen-rayon) | Adds `wasm-bindgen-rayon` + `rayon`; exports `async initThreadPool(n)` which calls `startWorkers(module, memory, builder)`; each of the `n` workers is a module Worker created from `new Worker(new URL('./workerHelpers.js', import.meta.url), {type:'module'})`; the worker calls `initSync({module, memory})`, then receives the Rayon `ThreadBuilder` over a Rust channel and runs it. Requires wasm-bindgen `--target web`; the README recommends Vite and says Vite has the needed worker/plugin handling built in; the no-bundler feature fetches `import.meta.url` into a blob and starts a blob module Worker. | https://github.com/RReverser/wasm-bindgen-rayon (`README.md`, `src/lib.rs`, `src/workerHelpers.js`, `src/workerHelpers.no-bundler.js`) |
| Pool (Vite) | Vite's `worker.format` is `'es'` or `'iife'`, default `'iife'`; our app config already sets `worker: { format: "es" }`, while the npm package's `vite.worker.config.ts` does not set it and `vite.config.ts` builds three entries (`index`, `worker`, `configRulesWasm`) with `assetsInlineLimit: 0`. wasm-bindgen's snippet directory and its worker helper must be included in the emitted worker/JS output. | https://vite.dev/config/worker-options (read 2026-12-31); `web/app/vite.config.ts`; `web/packages/ares-wasm-js/vite.config.ts`; `web/packages/ares-wasm-js/vite.worker.config.ts` |
| Pool (npm package) | `@ares-slicer/wasm` publishes `dist` (excluding `dist/wasm`), with exports `.`, `./simplify`, `./worker`, `./configRulesWasm`, `./ares_wasm_bg.wasm`, `./ares-gcode-js-runner.wasm`; `sideEffects` only marks `./dist/worker.js`. A threaded build adds wasm-bindgen snippet/worker output (and, with a second engine, another wasm), so the package's `files`/`exports`/consumer fixture need the extra emitted files. | `web/packages/ares-wasm-js/package.json`; `web/e2e/consumer/package.json` |
| Pool (own pool) | A small own pool would use the existing `worker.ts` queue/protocol and `SharedArrayBuffer` + `Atomics.wait/notify` to dispatch chunks; it still needs the same atomics/build-std toolchain and TLS/shared-memory link flags; Vite would need a module worker entry (the app already has `worker.format: "es"`; the package builds its worker with a separate config) and the package must publish that worker and its glue. | `web/packages/ares-wasm-js/src/worker.ts`; `web/packages/ares-wasm-js/src/workerQueue.ts`; `web/packages/ares-wasm-js/vite.worker.config.ts`; `web/app/vite.config.ts` |
| CSP | No Content-Security-Policy header is set in the repository today (`rg` over the tree finds no CSP/`worker-src`/`wasm-unsafe-eval`); `_headers` sets COOP `same-origin`, COEP `require-corp`, CORP `same-origin`, nosniff. If a CSP is added, WebAssembly loading/execution requires `'wasm-unsafe-eval'` in `script-src`, and Worker scripts are governed by `worker-src` (fallback `child-src` -> `script-src` -> `default-src`); bundled wasm-bindgen-rayon workers are same-origin module workers (`worker-src 'self'`), its no-bundler path uses a blob Worker (`blob:`). | `web/app/public/_headers`; `rg -n -i 'content-security-policy|worker-src|wasm-unsafe-eval' .` -> no hits; https://developer.mozilla.org/en-US/docs/Web/HTTP/Reference/Headers/Content-Security-Policy/script-src ; https://developer.mozilla.org/en-US/docs/Web/HTTP/Reference/Headers/Content-Security-Policy/worker-src (read 2026-12-31) |
| Memory (spec) | A shared `WebAssembly.Memory` must have a `maximum`; page size is 64 KiB; for `i32` the spec limit is 65536 pages (4 GiB); engines may clamp the reservation. | https://developer.mozilla.org/en-US/docs/Web/JavaScript/Reference/Global_Objects/WebAssembly/Memory/Memory (read 2026-12-31) |
| Memory (Chromium) | Chromium 156 Linux headless (`HeadlessChrome/156.0.0.0`), cross-origin isolated probe: shared memory accepted every `maximum` from 1 through 65536 pages (4 GiB); 65537 pages throws `RangeError ... above the upper bound 65536`; `initial` up to 4096 pages (256 MiB) accepted with maximum 65536. This is descriptor acceptance, not RSS commitment. | Command run 2026-12-31: `probe_memory.mjs` (Playwright Chromium 156, evidence in `probe_memory.json`) |
| Memory (Firefox) | SpiderMonkey `WasmMemory.cpp` defines max memory pages on 64-bit as `min(max validation pages, ArrayBufferObject::ByteLengthLimit / 64 KiB)`: `ByteLengthLimit` is 16 GiB on 64-bit, so 65536 pages (4 GiB) for memory32; on 32-bit it returns `INT32_MAX / 65536` = 32767 pages (~2 GiB - 64 KiB). `WasmJS.cpp` rejects `shared: true` without a specified `maximum`. | https://raw.githubusercontent.com/mozilla/gecko-dev/master/js/src/wasm/WasmMemory.cpp (`MaxMemoryPages`, lines 316-335); https://raw.githubusercontent.com/mozilla/gecko-dev/master/js/src/vm/ArrayBufferObject.h (lines 229-238); https://raw.githubusercontent.com/mozilla/gecko-dev/master/js/src/wasm/WasmJS.cpp (lines 777-780) (read 2026-12-31) |
| Memory (WebKit / iPhone) | WebKit's `PageCount::maxMemory32PageCount` is `64 * 1024` (4 GiB); shared memory creation reserves `min(declaredMaximumBytes, maxAllocatableBytes)`, where `maxAllocatableBytes = min(maxBufferByteLength, maxGrowableBufferReservationBytes)`. On iOS (`BPLATFORM(IOS_FAMILY)`) `Gigacage::primitiveAddressSpaceBudget` is 16 GiB, so `maxGrowableBufferReservationBytes` is 4 GiB; on non-iOS 64-bit it is 16 GiB. Thus WebKit accepts a declared memory32 maximum up to 65536 pages (4 GiB) and caps the virtual reservation at 4 GiB on iPhone; initial/grown pages are still committed physical memory and subject to device memory pressure. | https://raw.githubusercontent.com/WebKit/WebKit/main/Source/JavaScriptCore/wasm/WasmMemory.cpp (`tryCreate`, `maxAllocatableBytes`); `Source/JavaScriptCore/runtime/PageCount.h` (`maxMemory32PageCount`); `Source/bmalloc/bmalloc/Gigacage.h` (`primitiveAddressSpaceBudget`) (read 2026-12-31) |
| Memory (stacks) | Our build sets the stack to 4 MiB with `-C link-arg=-zstack-size=4194304`; each wasm worker in a pool needs its own shadow stack in the shared linear memory, so a pool of N workers adds (N+1) stacks; wasm-bindgen-rayon's link flags export TLS (`__wasm_init_tls`, `__tls_size`, `__tls_align`, `__tls_base`) and `--shared-memory`/`--import-memory` for this layout. The prototype will measure the actual memory high-water. | `web/packages/ares-wasm-js/scripts/build-wasm.mjs`; `rust-lld -flavor wasm --help` (lists `--shared-memory`, `--import-memory`, `--max-memory`, `--stack-first`); wasm-bindgen-rayon README link flags |
| Isolation / second engine | The app enables COOP+COEP (`_headers`, Vite dev/preview headers) and the smoke test asserts `crossOriginIsolated && typeof SharedArrayBuffer === "function"` in the page and the slicer worker. Without those headers, Chromium 156 probe shows `crossOriginIsolated=false` and `SharedArrayBuffer` is `undefined` (constructor throws `ReferenceError`); shared WebAssembly.Memory construction still returns an object in the probe, but `SharedArrayBuffer` is not exposed. wasm-bindgen-rayon recommends two builds (threaded and unthreaded) selected by feature detection, so npm consumers without isolation need the existing unthreaded engine as a second file/fallback. | `web/app/public/_headers`; `web/app/vite.config.ts`; `web/pages/smoke.spec.ts`; command `probe_isolation.mjs` (Chromium 156, evidence `probe_isolation.json`); wasm-bindgen-rayon README "Feature detection"; MDN SharedArrayBuffer "must be in a secure context and cross-origin isolated" |
| Size limit | Cloudflare Pages rejects files above 25 MiB: `PAGES_FILE_LIMIT_BYTES = 25 * 1024 * 1024 = 26,214,400` bytes (`pagesLimit.ts`), checked by `smoke.spec.ts` and `check-pages-size.mjs`. The rebuilt after-repair wasm is 25,964,640 bytes, leaving 249,760 bytes below the limit; a threaded engine (or a second engine) therefore has to be measured against this per-file limit in point 2. | `web/pages/pagesLimit.ts`; `web/scripts/check-pages-size.mjs`; `web/pages/smoke.spec.ts`; `ls -l web/packages/ares-wasm-js/src/wasm/ares_wasm_bg.wasm` after rebuild (2026-12-31) |
| Cancel | `CancelToken` is `Arc<AtomicBool>` with `cancel()`, `is_canceled()`, `check() -> Result<(), SliceError>` (`SliceError::Canceled`); `parallel.rs` checks it in every Rayon closure and collects `Result`s, so a cancelled parallel job returns `Err(Canceled)` after in-flight items finish. The wasm adapter has no cancel call into a running slice (`crates/ares-wasm/src/status.rs`: "cancellation is not ported"); today `WorkerClient.terminate()` terminates the slicer worker and rejects pending requests. | `crates/ares-core/src/slicer_context/cancel.rs`; `crates/ares-core/src/parallel.rs`; `crates/ares-wasm/src/status.rs`; `web/packages/ares-wasm-js/src/workerClient.ts` (`terminate`) |
| Panic / worker failure | The target compiles with `panic-strategy: abort`; `ares-wasm` installs a panic hook that calls `aresWasmPanic`; the current `workerCrash.ts` handles traps only in the main slicer worker (`self.onerror` + `trapped`) and posts a HardCrash message. wasm-bindgen-rayon's pool workers are separate Workers created inside `startWorkers` with no `onerror` handler in `workerHelpers.js`, so a pool-thread trap is not covered by the current HardCrash path and must be tested in point 2. | target-spec command above; `crates/ares-wasm/src/panic_hook.rs`; `web/packages/ares-wasm-js/src/workerCrash.ts`; wasm-bindgen-rayon `src/workerHelpers.js` |
| Progress | Slicing status is delivered synchronously from the wasm call to the main slicer worker's `onStatus(percent, text)` JS callback; `status.rs` swallows callback exceptions and has no cross-thread queue. A pool needs progress to be accumulated/forwarded from workers without calling a main-worker JS callback from a pool thread. | `crates/ares-wasm/src/status.rs`; `crates/ares-wasm/src/plater/slice.rs`; `web/packages/ares-wasm-js/src/worker.ts` |

## Point 1 conclusions

- There is no stable way to build the threaded wasm with the pinned toolchain:
  stable 1.99.0 rejects `-Z build-std`, and even `RUSTC_BOOTSTRAP=1` needs the
  missing `rust-src` component; Cargo 1.101 documentation still requires a
  nightly toolchain. The prototype therefore has to use a temporary nightly
  (or add `rust-src` outside the committed pin) without changing the pinned
  `rust-toolchain.toml`.
- Chromium, Firefox and WebKit all accept a shared memory32 `maximum` up to
  65536 pages (4 GiB) on 64-bit; Firefox 32-bit caps at 32767 pages and WebKit
  caps the virtual reservation at 4 GiB on iPhone. Descriptor acceptance is not
  physical memory: the pool still pays its own stacks, TLS and committed pages.
- Pages already provide cross-origin isolation; npm consumers without it have
  no `SharedArrayBuffer`, so a threaded engine needs the existing unthreaded
  engine as a second file/fallback. The rebuilt wasm is already only 249,760
  bytes below the 25 MiB Pages limit, so point 2 must measure both file sizes.
- Baseline after the seam repair (3 runs, CPUs 24-27, load average 38-47):
  benchy median 9.04 s (10.92 / 8.71 / 9.04), tree median 18.82 s (19.02 /
  18.22 / 18.82), measured in `2026-12-31-slice-speed.md`.

## Prototype 2a: toolchain, engine B and D, benchy

- Toolchain: own `RUSTUP_HOME=~/ares-evidence/worker30/rustup`, Rust 1.99.0
  (`b940084d7 2026-09-28`) with `rust-src` and `wasm32-unknown-unknown`;
  `RUSTC_BOOTSTRAP=1`, `-Zbuild-std=std,panic_abort`; same `wasm-release`
  profile and `-C target-feature=+simd128` plus
  `+atomics,+bulk-memory`, `--shared-memory`, `--max-memory=4294967296`,
  `--import-memory`, `--export=__wasm_init_tls/__tls_size/__tls_align/__tls_base`
  and `--export=__heap_base` (required by wasm-bindgen 0.2.121's thread
  transform; without it: `failed to find __heap_base for injecting thread id`).
  wasm-bindgen-rayon 1.3.0 works with the pinned wasm-bindgen 0.2.121 (it pulls
  crossbeam-channel 0.5.17, rayon web_spin_lock / wasm_sync 0.1.2, web-sys 0.3.98).
- Allocator: `library/std/src/sys/alloc/wasm.rs` in that rust-src has one
  `static LOCKED: Atomic<i32>` (line 66) and `lock()` spins with
  `LOCKED.swap(1, Acquire)` (line 72); `alloc`, `alloc_zeroed`, `dealloc`,
  `realloc` each take it (lines 33, 41, 49, 57).
- `gcode_emit/pipeline.rs:82` stays on the inline wasm path: its threaded
  path uses `std::thread::scope`, which wasm32-unknown-unknown does not have;
  engine D therefore still matches A's inline pipeline, and other Rayon loops
  use the `wasm-threads` gate.
- Benchy, engine B = threaded engine with pool 1, D = same engine with pool 4,
  3 alternating runs each (A/B/D, B/D/A, D/A/B) in fresh pages, CPUs 24-27.
  Load average was extreme during this run (268-329; each row's load is in
  `benchmark_benchy_2a_real.json`):

| variant | threads | slice ms (3 runs) | median ms | start ms | wasm high-water | G-code SHA-256 = A |
|---|---:|---:|---:|---:|---:|---|
| A | 0 | 20042.9 / 20763.9 / 20258.6 | 20258.6 | 259-437 | 193.6 MB | yes |
| B | 1 | 12278.6 / 19400.9 / 19369.1 | 19369.1 | 321-380 | 195.9 MB | yes (07728e00...) |
| D | 4 | 10998.8 / 12729.6 / 13073.7 | 12729.6 | 310-438 | 201.0-203.6 MB | yes (07728e00...) |

- Engine file size: threaded wasm 27,236,732 bytes (A 25,964,640); it is
  1,022,332 bytes above the 25 MiB Pages limit (26,214,400).

## Prototype 2b: complete table, profile, experiment

### Optimizer step

`build-wasm.mjs` runs `cargo build -p ares-wasm --target wasm32-unknown-unknown
--profile wasm-release`, then `wasm-bindgen --target web
--omit-default-module-path`; there is **no wasm-opt or other optimizer step**
after wasm-bindgen. `wasm-release` inherits release (`opt-level = 3`,
`lto = "thin"`, `strip = "symbols"`) with `codegen-units = 1`. The threaded
build uses the same compiler, profile and wasm-bindgen arguments.

### Counted table

Fresh page per run, CPUs 24-27 (E: 24-31), 3 alternating counted runs per
cell; a run counted only when `who-cpu.sh` before and after showed no foreign
thread above 10%. Load average is the range over the counted runs. `start` is
the median (range) of engine init + `initThreadPool` in ms on the fresh page;
memory is the WebAssembly memory high-water (median). Engine files: A
25,964,640 bytes (below the 25 MiB Pages limit); threaded B/C/D/E 27,236,732
bytes (same file, different pool size at runtime; above the limit by 1,022,332
bytes until TODO 741).
All B/C/D/E G-code SHA-256 equals A (yes in every row).

| project | engine | slice median ms | start ms | memory MB | SHA = A | thrown away | load |
|---|---|---:|---:|---:|---|---:|---:|
| benchy | A | 12888.0 | 224 (198-233) | 193.6 | yes | 0 | 138-141 |
| benchy | B (1) | 12000.1 | 222 (205-271) | 195.9 | yes | 1 | 139-151 |
| benchy | C (2) | 8542.7 | 254 (219-275) | 193.9 | yes | 1 | 142-152 |
| benchy | D (4) | 7707.9 | 247 (246-318) | 203.6 | yes | 1 | 139-154 |
| benchy | E (8) | 9201.5 | 273 (254-281) | 212.3 | yes | 0 | 140-149 |
| bunny | A | 31708.0 | 223 (216-249) | 675.7 | yes | 3 | 154-166 |
| bunny | B (1) | 29720.0 | 280 (227-300) | 677.8 | yes | 1 | 158-167 |
| bunny | C (2) | 19174.4 | 276 (264-364) | 680.1 | yes | 0 | 152-161 |
| bunny | D (4) | 16744.4 | 281 (265-297) | 686.5 | yes | 0 | 148-167 |
| tree | A | 20840.6 | 197 (171-213) | 265.7 | yes | 0 | 161-188 |
| tree | B (1) | 27355.3 | 312 (284-326) | 271.3 | yes | 2 | 191-197 |
| tree | C (2) | 17144.1 | 281 (208-307) | 274.7 | yes | 0 | 166-206 |
| tree | D (4) | 14180.9 | 377 (248-405) | 281.0 | yes | 0 | 162-202 |
| tree | E (8) | 14314.8 | 310 (274-403) | 294.8 | yes | 0 | 162-202 |
| normal | A | 14260.1 | 221 (217-240) | 218.2 | yes | 0 | 132-190 |
| normal | B (1) | 16169.3 | 243 (223-327) | 220.5 | yes | 1 | 108-192 |
| normal | C (2) | 10613.9 | 247 (223-271) | 226.6 | yes | 0 | 125-185 |
| normal | D (4) | 9810.1 | 308 (269-333) | 233.6 | yes | 1 | 96-138 |

### CPU profile of D (benchy) and experiment

Condition: D benchy with the unstripped profiling build (`engineT-prof`,
`-C strip=none`), CPUs 24-27, clean `who-cpu` before/after, load average
70.4/72.9 (before/after), profiled slice 9388 ms (sampling adds overhead; the
stripped table run is 7708 ms). All 5 V8 profiles were collected: main
renderer and 4 pool workers. Shares are of all samples (sum of per-thread
sample wall time, 47.14 s); "active" excludes waiting samples (48.48% of all).

| share | of all samples | of active samples |
|---|---:|---:|
| pool waiting (workers `Condvar::wait` 40.6% + main `LockLatch::wait_and_reset` 10.9%) | 51.52% | - |
| allocator (std wasm spin lock + dlmalloc; lock inlined into alloc/dealloc/realloc) | 4.59% | 9.47% |
| inline G-code stage 2/3 (`pipeline`, `cooling`, `fan_mover`, `processor`) | 0.68% | 1.40% |
| all `gcode_emit` including serial stage 1 | 2.14% | 4.41% |
| main serial work that is serial natively too (main active minus inline stage 2/3 minus main allocator: project load/XML 2.87%, quickhull 0.58%, mesh slicer 0.27%, G-code stage 1 0.71%, other 3.08%) | 7.51% | 15.49% |
| worker active work (all workers non-waiting; includes 3.66% allocator) | 39.37% | 81.22% |
| main active work | 9.11% | 18.79% |

Largest allowed experiment share is the allocator (4.59% of all, 9.47% of
active) versus inline pipeline stage 2/3 (0.68% of all). Experiment:
`orx-parallel-wasm-allocator 0.2.1` (`WasmParallelAllocator<64>`, Talc sharded
heaps with a `#[thread_local]` shard id) declared as `#[global_allocator]` in
`ares-wasm` under the prototype feature `wasm-allocator`. Before/after,
D benchy, 3 counted alternating runs, clean `who-cpu`, load 60.5-68.4 (BASE)
and 60.9-67.7 (ALLOC):

| engine | slice median ms (runs) | wasm memory MB | SHA = A | thrown away | load |
|---|---:|---:|---|---:|---:|
| BASE (std allocator) | 7107.3 (7794.5 / 6708.9 / 7107.3) | 201.0 | yes | 1 | 60.5-68.4 |
| ALLOC (orx 64 shards) | 7131.3 (7018.8 / 7879.7 / 7131.3) | 272.2 | yes | 2 | 60.9-67.7 |

The thread-aware allocator is within noise on time (+0.3%) and raises wasm
memory high-water by 35% (retained shard heaps); G-code stays identical. The
base std allocator remains the prototype choice.

### Native command line upper limit (4 threads, CPUs 24-27)

`ares-bvh-778 --no-check --slice 0`, `RAYON_NUM_THREADS=4`, 3 counted runs
each, clean `who-cpu`, load 47-75; thrown away 0/0/1/0 for
benchy/bunny/tree/normal:

| project | native wall median s | native CPU median s | native RSS MB | browser D median s | D / native |
|---|---:|---:|---:|---:|---:|
| benchy | 5.36 | 9.85 | 203 | 7.71 | 1.44 |
| bunny | 9.31 | 25.47 | 362 | 16.74 | 1.80 |
| tree | 5.63 | 12.36 | 224 | 14.18 | 2.52 |
| normal | 5.35 | 8.51 | 232 | 9.81 | 1.83 |

Loads differ between the browser table (96-206) and the native run (47-75),
so this line is the order of magnitude, not a same-load ratio.

## Prototype 2c: failures, terminate, second slice, start

These are behavior runs on CPUs 24-27 with a prototype worker page that puts
the threaded engine in a dedicated Worker (pool 4), rejects pending calls on
terminate like `WorkerClient.terminate()`, and implements `restartEngine` as
`location.reload()` (the same reload `web/app/src/state/engineRecovery.ts`
does). Load average was ~60-100; times are single samples, not clean-CPU
medians. The prototype export `protoPanicInPoolThread()` calls
`rayon::spawn(|| panic!("pool thread panic"))` in `ares-wasm`.

| case | what the page sees | working engine after restartEngine | memory |
|---|---|---|---|
| cold start | engine init + `initThreadPool(4)` succeeds in 0.36-0.45 s; wasm memory 14.3 MB; no errors | - | Chrome process tree RSS ~1.45 GB |
| warm start (reload) | engine init + pool in 0.22-0.29 s; no errors | - | RSS ~1.37-1.57 GB after restart |
| second slice, same page | benchy succeeds both times (6.6-7.3 s then 5.0-5.7 s), SHA-256 equal to A, no errors | not needed | wasm high-water 201-203 MB (one run 219 MB after the second slice); RSS +30-50 MB; high-water is retained |
| terminate during a slice (bunny) | pending promise rejects with `Ares worker terminated` (WorkerClient behavior); no page error events | yes: reload + startEngine slices benchy in 5.3-5.5 s, SHA equal A | RSS drops ~90-350 MB on terminate (1823→1737 / 1873→1523 MB); the 5 worker CDP targets keep the same IDs until reload; after reload all 5 target IDs are new and RSS is 1.57 GB |
| panic in one pool thread | `protoPanicInPoolThread()` returns; page events are empty, no HardCrash; the next benchy slice still succeeds (5.86 s, SHA equal A) | yes after reload (5.25 s, SHA equal A) | RSS unchanged on the panic (1566→1566 MB); after the following slice 1495 MB; reload gives 1365 MB |
| panic in all 4 pool threads | page events still empty, no HardCrash; the next benchy slice hangs (10 s timeout, no rejection) | yes: reload gives a working engine (5.25 s, SHA equal A) | RSS 1397 MB before reload, 1365 MB after reload; memory is freed only when the page reloads |

## Waiting stages in the D profile

From the clean D benchy trace above (load 70.4/72.9; profiled slice 9.40 s),
aligning main-thread samples with all 4 pool workers in `Condvar::wait`: the
wall time with all four pool workers waiting is 45.97% of the slice (main
active during those samples 45.1%; the remaining 0.8% is both main and pool
waiting). Stages running while the pool waits, as share of the 9.40 s slice:

| stage while all 4 pool workers wait | share of wall |
|---|---:|
| loading (project XML/zip/model: expat, quick_xml, miniz, model_xml, options) | 15.61% |
| G-code (all `gcode_emit`, including inline stage 2/3) | 6.72% |
| allocator (std wasm spin lock + dlmalloc) | 4.66% |
| quickhull | 2.85% |
| seam placement (BVH build, short-edge collapse, alignment) | 2.02% |
| mesh slicer | 1.34% |
| other geometry (clipper2, voronoi, predicates) | 1.12% |
| perimeters | 1.06% |
| infill | 0.23% |
| supports | 0.01% |
| other serial work (viewer update/convert, options, misc) | 9.51% |

Main waits for the pool in `rayon_core::latch::LockLatch::wait_and_reset`
10.87% of all samples (54.4% of main-thread samples); each pool worker waits
40.6% of its own samples in `Condvar::wait`.

## wasm-opt on engine A and D

Binaryen 133 from the pinned nixpkgs (`nix build` out-link
`~/ares-coord/gcroots/w30-binaryen-130`, `wasm-opt version 133`). Commands:
`wasm-opt --enable-simd --enable-bulk-memory --enable-nontrapping-float-to-int
-O3` for A, the same plus `--enable-threads` for D; O4 variants add
`--converge`. No `--fast-math`, no float-changing option. Optimized on
`ares_wasm_bg.wasm` after `wasm-bindgen`; same JS glue. 3 counted alternating
runs per project, clean `who-cpu` rule; loads 28-67; thrown-away runs per
engine: A 3, A3 4, A4 0, D 5, D3 3, D4 3.

| engine | wasm bytes | gzip bytes | start ms median (range) | benchy ms | bunny ms | tree ms | normal ms | SHA-256 = A |
|---|---:|---:|---:|---:|---:|---:|---:|---|
| A | 25,964,640 | 9,306,087 | 215 (207-241) | 11654.1 | 26052.6 | 20403.1 | 14415.1 | yes |
| A -O3 | 24,339,081 | 9,166,147 | 205 (187-224) | 11345.2 | 30108.8 | 19677.6 | 15682.3 | yes |
| A -O4 --converge | 24,362,054 | 9,181,649 | 203 (187-221) | 11561.3 | 32864.4 | 23595.6 | 17050.6 | yes |
| D | 27,236,732 | 9,562,719 | 286 (279-320) | 7552.5 | 15269.5 | 11286.7 | 9509.0 | yes |
| D -O3 | 25,562,341 | 9,392,109 | 268 (236-279) | 8671.9 | 15365.8 | 11789.5 | 9168.1 | yes |
| D -O4 --converge | 25,584,977 | 9,405,367 | 287 (265-301) | 7741.8 | 19737.6 | 14012.4 | 12264.8 | yes |

All G-code SHA-256 values equal the A baseline per project. `-O3` reduces raw
wasm size by 6.26% (A) and 6.14% (D), and gzip by 1.50% / 1.78%; `-O4
--converge` is slightly larger than `-O3` (+22,973 / +22,636 bytes) and took
about twice as long to run (about 50 min vs 25 min under the host load). Slice
times are noisy at load 28-67 and show no consistent gain (A -O3: -2.7%, +15.6%,
-3.6%, +8.8% vs A on benchy/bunny/tree/normal; D -O3: +14.8%, +0.6%, +4.5%,
-3.6% vs D); start times are unchanged within noise.

Raw size gain is above 5%, so adopting it would need: binaryen (the pinned
nixpkgs binaryen 133, or a pinned prebuilt in the CI toolchain image and
`flake.nix` devShell) on PATH; in `build-wasm.mjs`, after `wasm-bindgen`, run
`wasm-opt --enable-simd --enable-bulk-memory --enable-nontrapping-float-to-int
[--enable-threads for the threaded build] -O3 ares_wasm_bg.wasm -o
ares_wasm_bg.wasm` (no `--fast-math`); keep the G-code SHA parity check and
the Pages 25 MiB check; O4 `--converge` is not worth its extra run time here.
No release build change yet.


## One engine per plate (no shared memory)

Prototype: `web/packages/ares-wasm-js/scripts/engine-per-plate-proto.mjs`.
Engine is the normal engine A (stable toolchain), one dedicated Worker per
engine. Every Worker receives its own copy of the full project bytes and the
full system catalog (`system-presets.json`, 22,134,758 bytes) plus the project
filename and the plate ids the page hands it; the page dispatches plates
dynamically to whichever Worker is free. Each Worker builds its own wasm
module, parses the catalog (`PresetCatalog.fromJson`), loads the project and
plate list (`new PlaterSession(bytes, filename)`) and composes its own config;
no handle is shared between Workers. Bytes and catalog must be copied per
Worker (a transferred buffer can only go to one Worker): the page copies the
project bytes with `bytes.slice()` and structured-clones the catalog string.

| payload / repeated work per Worker | four-equal | four-different |
|---|---:|---:|
| project bytes sent | 10,217,522 B | 3,686,155 B |
| catalog JSON sent | 22,134,758 B | 22,134,758 B |
| engine wasm instantiated | 25,964,640 B | 25,964,640 B |
| worker init / catalog / project load median | 0.14 / 1.33 / 4.93 s | 0.13 / 1.20 / 1.69 s |
| wasm memory at ready per Worker | 260.1 MB | 186.0 MB |

Measurements on CPUs 24-27, 3 counted runs per cell with the clean `who-cpu`
rule, loads 26-55 (machine load was not quiet despite the clean CPUs); thrown
away runs: equal 1/2/4 Workers 5/2/1, different 3/3/1. `first`/`last` are ms
from starting worker creation to the first/last plate result; worker ready is
the median per-worker init+catalog+project-load time; memory is wasm high-water
summed over live Workers; RSS is the Chrome process tree (baseline 1.25-1.28 GB
before Workers). All plate G-code SHA-256 values equal the 1-Worker baseline
(the "Slice all" sequential path) in every row.

| project | Workers | first ms | last ms | worker ready ms (all ready) | wasm MB sum | RSS MB after (after terminate) | G-code = 1 Worker |
|---|---:|---:|---:|---:|---:|---:|---|
| four-equal | 1 | 19355 | 56447 | 6564 (6564) | 368.7 | 1599 (1269) | yes |
| four-equal | 2 | 18410 | 31241 | 6129 (6138) | 737.4 | 1889 (1264) | yes |
| four-equal | 4 | 21732 | 22777 | 6606 (8550) | 1474.8 | 2474 (1275) | yes |
| four-different | 1 | 29069 | 46351 | 3133 (3133) | 783.7 | 1959 (1278) | yes |
| four-different | 2 | 12389 | 27114 | 3257 (3293) | 1093.7 | 2301 (1264) | yes |
| four-different | 4 | 7386 | 32045 | 4244 (5047) | 1677.8 | 2555 (1267) | yes |

Per-plate G-code SHA-256 (equal/different): four-equal 07728e00dbb2,
2ad24f51daf2, 03839249b17c, 72aaf3f4451a; four-different 17d2176da785,
2ad24f51daf2, df4ad3c89634, c83856ec6498. Cancelling after 1.2 s with 4
Workers terminated all Workers, rejected every pending plate with
`Error: cancelled`, left no page error events, and returned RSS from 2426 MB
during the slices to 1218 MB after 3 s; no plate completed before the cancel.
