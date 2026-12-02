# JavaScript runner for final G-code

[ARD-0112 decision 11](ard-0112-plugin-host.md) permits one digest-pinned JavaScript runner asset. OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) dispatches `psGCodePostProcess` on the completed export in `src/slic3r/GUI/PostProcessor.cpp:266–313`. The Ares host adapts the runner to the existing `PluginSliceSession`, `HookInput::GCodePostProcess` and `HookEdit::ReplaceGCode` seam. Core retains selection, option resolution, reanalysis and publication. This slice covers explicit CLI and Worker attachments to that hook. Hot reload, package storage, embedded plugins and other steps are deferred.

## Attachment and JavaScript contract

`ares slice --ares-js-plugin SOURCE --ares-plugin-declaration JSON` supports the existing single-plate 3MF G-code route. The existing binary attachment and JS attachment are mutually exclusive. The browser uses `sliceProject` with `jsGCodePlugin: { source: string; declarationJson: string }`. Both adapters supply the same existing declaration and scoped override formats. The source limit is 1 MiB of UTF-8 bytes. The declaration and option limits are 64 KiB each. G-code input and output retain the 24 MiB cap.

The script defines a global `gcodePostProcess(gcode, options)` function. It receives a `Uint8Array` and the declared values grouped by `filament`, `print` and `printer`. Integer values are `BigInt`. Boolean, Number, Text and Enum keep their existing types. A `Uint8Array` return value replaces the export and `undefined` leaves it unchanged. Errors reject the slice before publication. Each invocation uses a fresh instance and QuickJS context. It provides deterministic ECMAScript built-ins, including a pinned numeric implementation and canonical NaN results. Time, randomness, external I/O, threads and shared memory are unavailable. The runner uses the final G-code ABI's allocation and packed result exports. Its private input also frames the source and the integer option keys along with the existing options JSON.

## Validation and metering

The host checks the exact release asset digest and fixed ABI before compilation. The runner is built with pinned `rquickjs` 0.14.0 in a separate build. The host validates no imports or start function, one unshared wasm32 memory, at most 128 combined slots and 320 control frames per function, and one fixed `funcref` table of at most 1,024 entries initialized by active elements. The profile admits scalar floating point and indirect calls. Runtime table mutation, tail calls and threads are disallowed. The 2 MiB raw cap and 4 MiB transformed cap apply to the pinned asset. The ordinary WASM guest profile keeps its current limits.

Use the same instrumented bytes in Wasmtime and browser WebAssembly. Allocation, script setup and the hook share 100 million fuel units. Both direct and indirect guest calls count toward the 128 active frame limit. Cap guest memory at 1,024 pages. Canonicalize NaNs from floating-point operations with engine-dependent NaN results. Revalidate the instrumented binary and keep fuel, depth and guest trap errors distinct. The earlier runner probe measured 1,216,950 bytes raw and confirmed identical edit and limit outcomes in Wasmtime, Chromium and WebKit. It exceeds the ordinary guest cap by 168,374 bytes and uses a fixed 590-entry function table. The landing build has its own release digest and measurements.

## Separate release asset

Distribute `ares-gcode-js-runner.wasm` alongside the CLI executable and as a versioned asset of `@ares-slicer/wasm`. The CLI reads it when explicitly attaching JS. Set `AresSlicerOptions.jsRunnerUrl` to the package asset URL. The Worker fetches it on demand. The host rejects missing or mismatched assets and verifies the digest before instrumentation. The CLI and `ares_wasm_bg.wasm` carry the loader and digest. Record the standalone asset's raw, gzip-9 and Brotli-11 byte counts separately from changes to the CLI, core Wasm and Worker script.

The package builds copy the release asset from `tools/gcode-js-runner/assets/`. Native distributors copy the same file and its license notice next to the executable. Rebuild the asset from the locked standalone crate with Rust 1.99.0 and Clang 21.1.8 using `ARES_RUNNER_CLANG=/path/to/clang bash tools/gcode-js-runner/build.sh /absolute/path/ares-gcode-js-runner.wasm`. Update the host's digest pin when releasing a rebuilt asset.

## Verification

Compare a synthetic scoped-option comment edit from the public CLI and browser Worker with the exact unattached export plus the expected comment. Include the full-width integer case and unattached byte identity across both adapters. Run Wasmtime, Chromium and WebKit. Verify fuel exhaustion during source evaluation and the hook, deterministic failure before publication, same-Worker recovery, runner digest rejection and continued admission limits on ordinary WASM guests. Retain exact G-code bytes and hashes and the standalone release measurements.
