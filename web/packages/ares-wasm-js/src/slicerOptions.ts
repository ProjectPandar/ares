/** Direct BBL/Orca projects require the installed system preset bundle. */
export interface DirectProjectSliceOptions {
  /** Aborts this slice; the call rejects with the signal's reason. Requires a cross-origin isolated page (`SharedArrayBuffer`). */
  signal?: AbortSignal;
  /** Same `{vendors, imports}` JSON transport as `sliceWithProfiles`. */
  catalogJson?: string;
  /** Binary final G-code guest and its CLI-compatible JSON declaration. */
  gcodePlugin?: { wasm: Uint8Array; declarationJson: string };
  /** Explicit JavaScript final G-code attachment. Requires a configured JS runner URL. */
  jsGCodePlugin?: { source: string; declarationJson: string };
}

export interface AresSlicerOptions {
  /** A module worker running `@ares-slicer/wasm/worker`. */
  worker: Worker;
  /** URL of `@ares-slicer/wasm/ares_wasm_bg.wasm`. */
  wasmUrl: string | URL;
  /** URL of the lazy `@ares-slicer/wasm/ares_step_bg.wasm` STEP reader. */
  stepWasmUrl?: string | URL;
  /** URL of the separate `@ares-slicer/wasm/ares-gcode-js-runner.wasm` asset. */
  jsRunnerUrl?: string | URL;
  /** Called once with the HardCrash text when the module traps; every call fails with it from then on. */
  onCrash?: (message: string) => void;
  /** Creates a worker for a helper engine of `sliceAll`; required when `engines` is above 1. */
  createWorker?: () => Worker;
  /** The helper engines' WebAssembly URL; defaults to `wasmUrl`. */
  helperWasmUrl?: string | URL;
}
