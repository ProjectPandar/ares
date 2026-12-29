import { defineConfig } from "vite";

export default defineConfig({
  build: {
    lib: {
      entry: { simplify: "src/simplify.ts" },
      formats: ["es"],
    },
    target: "es2022",
    assetsInlineLimit: 0,
    emptyOutDir: false,
  },
});
