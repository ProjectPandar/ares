# Browser threads prototype: cost table (point 1)

Branch `w30/todo791-browser-threads-1231`, from `17f3021ac9`. Prototype only:
no release code, no pinned toolchain change, no `.github` change.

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
