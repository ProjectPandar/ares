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

export function runWasmOpt(wasmPath, cwd) {
  try {
    execFileSync("wasm-opt", [...WASM_OPT_FEATURES, "-O3", wasmPath, "-o", wasmPath], { cwd, stdio: "inherit" });
  } catch (error) {
    if (error.code === "ENOENT") {
      throw new Error("wasm-opt not found; install the pinned binaryen wasm-opt (scripts/ci/toolchain-image.env)", {
        cause: error,
      });
    }
    throw error;
  }
}
