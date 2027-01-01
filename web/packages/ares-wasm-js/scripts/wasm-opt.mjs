// Binaryen optimization of the final wasm-bindgen output with the module's own
// target features (the raw wasm target_features custom section; no --all-features).
import { execFileSync } from "node:child_process";

export const WASM_OPT_FEATURES = [
  "--enable-bulk-memory",
  "--enable-bulk-memory-opt",
  "--enable-call-indirect-overlong",
  "--enable-multivalue",
  "--enable-mutable-globals",
  "--enable-nontrapping-float-to-int",
  "--enable-reference-types",
  "--enable-sign-ext",
  "--enable-simd",
];

// V8 optimizes each function in one piece. Without a bound, inlining of functions with one caller builds pieces of up
// to 658 KB that take over a second and occupy every background thread of a 4-core machine: the page cannot draw then.
const WASM_OPT_LEVEL = ["-O3", "--one-caller-inline-max-function-size=300"];

export function runWasmOpt(wasmPath, cwd) {
  try {
    execFileSync("wasm-opt", [...WASM_OPT_FEATURES, ...WASM_OPT_LEVEL, wasmPath, "-o", wasmPath], {
      cwd,
      stdio: "inherit",
    });
  } catch (error) {
    if (error.code === "ENOENT") {
      throw new Error("wasm-opt not found; install the pinned binaryen wasm-opt (scripts/ci/toolchain-image.env)", {
        cause: error,
      });
    }
    throw error;
  }
}
