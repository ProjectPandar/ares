import { copyFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { defineConfig } from "vite";

const wasmFile = fileURLToPath(new URL("src/wasm/ares_wasm_bg.wasm", import.meta.url));
const stepWasmFile = fileURLToPath(new URL("src/wasm/ares_step_bg.wasm", import.meta.url));
const runnerAssets = ["ares-gcode-js-runner.wasm", "ares-gcode-js-runner.LICENSE.txt"];

export default defineConfig({
  build: {
    lib: {
      entry: { index: "src/index.ts", worker: "src/worker.ts", configRulesWasm: "src/configRulesWasm.ts" },
      formats: ["es"],
    },
    target: "es2022",
    assetsInlineLimit: 0,
    emptyOutDir: true,
  },
  plugins: [
    {
      name: "ares-copy-wasm",
      apply: "build",
      writeBundle(options) {
        copyFileSync(wasmFile, `${options.dir}/ares_wasm_bg.wasm`);
        copyFileSync(stepWasmFile, `${options.dir}/ares_step_bg.wasm`);
        for (const asset of runnerAssets) {
          copyFileSync(
            new URL(`../../../tools/gcode-js-runner/assets/${asset}`, import.meta.url),
            `${options.dir}/${asset}`,
          );
        }
      },
    },
  ],
});
