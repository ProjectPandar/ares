# Browser worker attachment for final G-code plugins

ARD-0112 uses the browser's WebAssembly engine to run the same guest ABI v1 that the native host runs on Wasmtime. OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) declares the injected dispatcher in `src/libslic3r/Print.hpp:132–138,1061–1064` and invokes the whole-file hook in `src/slic3r/GUI/PostProcessor.cpp:266–290`. Ares places the browser adapter in `ares-plugin-host` and attaches it through the existing `PluginSliceSession` in `ares-wasm`. Core owns selection, scoped options, reanalysis and G-code publication. [Architecture](ard-0112-plugin-host.md) · [Guest ABI](plugin-native-gcode-host.md)

## Worker interface

`AresSlicer.sliceProject(input, plate, overrides, options)` accepts one optional `gcodePlugin` on its existing options argument.

```ts
interface DirectProjectSliceOptions {
  catalogJson?: string;
  gcodePlugin?: { wasm: Uint8Array; declarationJson: string };
}
```

The caller supplies the same binary module and declaration JSON it would pass to `ares slice`. Passing JSON text preserves signed 64-bit integers through Rust deserialization. Projects that require a catalog still require one. Both the cached catalog and catalog-free paths accept an attachment. The project selects the guest through its manifest and `slicing_pipeline_plugin`. The project's scoped settings and the existing `overrides` argument supply option values. Without an attachment the worker passes no plugin session and exports byte-identical G-code. [CLI declaration and selection](plugin-cli-attachment.md)

The worker request copies the module bytes so the caller can reuse its buffer. `ares-wasm` loads the guest from those bytes and attaches one session for the processed project slice. The host validates and compiles the instrumented module using the worker's `WebAssembly.Module`. Each hook invocation creates a fresh `WebAssembly.Instance` with zero imports. The shared admission step checks the original module and the required export types before either engine compiles it. The existing guest ABI permits the integer subset with bulk memory and sign extension, one unshared wasm32 memory, and no start function, imports or tables. The compiler runs in the worker that owns the slicing request.

The adapter writes G-code and serialized options into the guest's allocation range and copies the accepted replacement back to Rust. It uses `BigInt` for the `i64` result and fuel global and refreshes the guest memory view after allocation and after the hook. Both runtimes use shared option encoding, result decoding and range validation. A load or hook error rejects the request before the worker publishes a new slice result or updates the viewer. The next request can slice again with a fresh session.

The slice covers explicit attachments on the direct project worker API. Project embedding, plater sessions, UI controls, JavaScript guests, hot reload, virtual files and other hook steps are deferred.

## Shared guest stack limit

Guest code can recurse through direct calls. A generous instruction budget alone can let it exhaust the engine stack before it runs out of fuel. Apply the same stack rules to the original module and the same depth instrumentation in the native and browser hosts.

| Limit | Definition | Failure |
| --- | --- | --- |
| 128 slots per function | Parameter count plus declared local count plus peak validator operand-stack height. Count original instructions and all declared functions. | Reject the module at load time. |
| 128 control frames per function | Peak validator control-stack height, including the function's implicit frame. | Reject the module at load time. |
| 32 active guest functions | The allocator or hook export starts at depth one. Direct callees count toward the same bound. | Report `WASM plugin call depth limit exceeded` before entering the callee. |

Use the original wasmparser function validation pass for the static limits. The count uses logical Wasm slots. It is portable across platforms and does not depend on native stack frame bytes. Revalidate the final instrumented module before giving it to either engine.

Append a private mutable depth global with 31 available nested calls. For each original direct `call`, debit fuel using the existing segment charge, then check and consume one depth slot before executing the call. Restore the slot after the call returns. These operations preserve the call arguments and any result on the operand stack. A callee can return through any of its control paths and the caller still restores the slot. A trap discards the instance. A denied call records a distinct stack failure in the existing instrumentation status global before trapping. Reserve this status separately from fuel exhaustion. The original module cannot reference either appended global. With tables, imports and tail calls excluded by admission, direct `call` covers every nested guest-function entry. The top-level allocator and hook share fuel. Each successful top-level return restores the full nested-call allowance.

The static limits bound the work of any one active guest frame and the depth limit bounds how many can be active. Wasmtime's existing 512 KiB machine stack cap and browser engine resource checks provide a second line of protection. The paired acceptance test uses live operands across nested calls near the bound to verify the configured limits on Wasmtime, Chromium and WebKit. Engine failures remain distinct from the portable depth error. This rule tightens the admitted ABI v1 subset on native too. It preserves the function signatures, argument encoding and existing fuel costs for modules within the limits. The existing raw module, declaration, linear memory, G-code and option byte limits still apply.

## Affected files

- `crates/ares-plugin-host` keeps common declaration decoding, admission, metering and ABI data handling alongside separate Wasmtime and browser adapters. The target-specific dependency graph keeps Wasmtime and Cranelift native. The browser adapter imports the browser WebAssembly bindings.
- `crates/ares-wasm/src/direct_project.rs` gives the existing processed project call the optional session and supports both catalog paths through the public `ares-core` request and hook interfaces.
- `web/packages/ares-wasm-js/src/{types,index,protocol,worker}.ts` exposes and transports the attachment. The worker sends the successful output through its existing processed-result path.

## Verification

Start with a public Playwright consumer of `@ares-slicer/wasm` that passes the same original guest bytes, declaration, cube 3MF, plate and overrides to the browser and to the built `ares` CLI. Use a synthetic project with byte-identical unattached exports from both entry points. Assert that baseline equality first. Then assert that both edited exports equal that baseline followed by the fixture's expected comment. Retain the fixture sources or a reproducible generator, raw CLI and browser G-code, and SHA-256 sums. Run the test against the CLI-only base and record the browser's missing edit before writing the adapter. Keep the browser output as bytes throughout the comparison.

Exercise repeated attached slices and an unattached slice on the same worker. Compare native and browser outcomes for allocation and hook fuel exhaustion, an invalid replacement range, and successful allocation or processing that grows memory. A failed browser request must reject before yielding a `SliceResult`, and a later valid request on that worker must succeed. Check the shared stack boundaries via the public CLI and browser interfaces. A guest at 32 active functions succeeds, a guest attempting a 33rd reports depth exhaustion, functions at the static limits load, and functions exceeding either static limit fail to load. Run the focused tests in Chromium and WebKit and include the existing native host tests.

Measure raw and compressed shipped `ares_wasm_bg.wasm` and worker JavaScript at the CLI-only base and candidate with the production build settings. The runtime spike measured a 498,683-byte raw Wasm increase for parser, encoder and browser bindings. Check the 25 MiB single-asset budget and verify the wasm32 dependency graph. Report the measured size separately from guest binaries supplied by users. [Runtime spike](../plugin-runtime-spike.md#metering-follow-up)
