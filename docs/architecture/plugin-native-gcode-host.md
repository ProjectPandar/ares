# Native WASM host: final G-code

[ARD-0112](ard-0112-plugin-host.md) replaces the GUI-side plugin host in OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`). `src/libslic3r/Print.hpp:132–138,1061–1064` defines the steps and injected dispatcher, and `src/slic3r/GUI/PostProcessor.cpp:266–313,498–506` runs whole-file hooks after export. Ares already ports those boundaries in [`ares-core`](plugin-p1-gcode-post-process.md), including [scoped options](plugin-p1-option-overrides.md). The destination here is `crates/ares-plugin-host`: a native Wasmtime adapter over the existing public core interface. Core does not change or depend on the host.

## Attachment

The native caller supplies a binary core module and a declaration containing the capability reference, version, and typed option declarations. `load_gcode_plugin` loads the module and returns a `PluginCapability` declaring only `GCodePostProcess`. The caller attaches it through `PluginSliceSession` and `SlicerContext::with_plugin_session`. Core owns selection, option resolution, replacement UTF-8 validation, reanalysis and publication; those policies are unchanged. No plugin attached means byte-identical export, even if the input names a capability. Plugin output makes no OrcaSlicer parity claim.

Loading validates and compiles, but does not instantiate or execute the module. Each invocation gets a fresh instance and store. Only the already-exposed finalized G-code and resolved declared option values cross the boundary. The host has no WASI, virtual files, or I/O callbacks. CLI attachment is deferred until a file convention binds module bytes to the capability declaration. Also deferred: embedded modules, browser runtime, JavaScript meta plugin, Python, hot reload and identity-based invalidation, other hooks, and a guest SDK.

## Guest ABI v1

The original module has no imports or start function and defines one unshared wasm32 linear memory exported as `memory`. It exports:

| Export | Contract |
| --- | --- |
| `ares_alloc_v1(i32) -> i32` | Reserve a writable range for the requested byte count and return its offset. The host writes G-code followed immediately by options in this range. |
| `ares_gcode_post_process_v1(i32, i32, i32, i32) -> i64` | Arguments are G-code offset and length, followed by options offset and length. All offsets and lengths are unsigned 32-bit bit patterns. Return all ones to leave the export unchanged. Otherwise return the replacement offset in the high 32 bits and length in the low 32 bits; a length of zero denotes an empty replacement. |

The G-code is length-delimited, not NUL-terminated. Options are compact UTF-8 JSON with `filament`, `print` and `printer` objects (including empty ones); both scope and option keys are sorted lexically. JSON booleans and finite numbers represent Boolean and Number options, and strings represent Text and Enum options. Integer options use signed decimal strings so the full `i64` range is representable. The declaration tells the guest which type to decode. For example: `{"filament":{"enabled":true},"print":{"mode":"7"},"printer":{"mode":"fast"}}`.

All ranges are guest-owned and may overlap the output. There is no `free` function: memory and globals are discarded after the call. The host checks offsets and sizes against guest memory and copies an accepted replacement into an owned byte buffer. No pointer into guest memory escapes the call.

## Metering

Validate the original module with the integer subset of Wasm 1.0 plus bulk memory and sign extension. Tables are not supported. Based on the [portable metering spike](../plugin-runtime-spike.md#metering-follow-up), append a reserved fuel global and instrument each executable straight-line segment, including loop reentry and branch targets. Original code cannot name the appended global. Debit both allocation and processing against the same budget. Memory copying, filling, initialization and growth each cost 65,536 units and work within the memory cap. Revalidate the transformed module. A distinct exhaustion marker is set before the injected trap. Other traps remain separate errors. Core adds the capability and step to invocation errors and does not publish an edit on failure.

The initial limits are 1 MiB original module, 64 MiB linear memory (the smaller of the guest maximum and 1,024 pages), 512 KiB native Wasm stack, 100 million fuel units per invocation, 24 MiB each for input/replacement G-code and 64 KiB for option bytes. Stack and host allocations have separate limits; portable fuel bounds guest instructions, not elapsed or compile time. Wasmtime's own fuel is not used.

The host uses Wasmtime 51.0.0 with defaults off and `anyhow`, `runtime`, `cranelift`, plus wasmparser and wasm-encoder 0.263.0. It uses workspace serde and serde_json for options. Only native builds select the host implementation and its dependencies; the workspace crate has no runtime on `wasm32`. Neither CLI nor the browser adapter links the engine. Cranelift increases cold build and link costs for native host consumers.

## Verification

Use a synthetic cube project and build a tiny WAT guest in the public integration test. Check that it appends the expected comment only when it sees the resolved scoped options, and compare the exact bytes with the same project sliced unattached plus the comment. Through the sink API, check that guest traps, fuel exhaustion in processing or allocation, and invalid guest ranges do not publish bytes. Check unsupported module loading and the guest memory limit. Compare unattached bytes on the same fixture before and after the host addition, and keep the existing parity suite unchanged. Run the workspace formatting, native and wasm32 Clippy checks, and focused nextest cases.
