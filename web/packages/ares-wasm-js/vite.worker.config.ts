import { defineConfig } from "vite";

// Keep the slicer worker one self-contained bundle; the multi-entry build shares the wasm glue.
export default defineConfig({
  build: {
    lib: { entry: { worker: "src/worker.ts" }, formats: ["es"] },
    target: "es2022",
    assetsInlineLimit: 0,
    emptyOutDir: false,
  },
});
