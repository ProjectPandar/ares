import { readFileSync } from "node:fs";
import react from "@vitejs/plugin-react";
import { defineConfig, type Plugin } from "vite";
// @ts-expect-error untyped build script
import { ensureOpenScadLibraries } from "./scripts/pack-scad-libs.mjs";
// @ts-expect-error untyped build script
import { ensureHandyModels } from "./scripts/pack-handy-models.mjs";

// The release version: package.json's, which every batch release bumps.
const { version } = JSON.parse(readFileSync(new URL("./package.json", import.meta.url), "utf8")) as { version: string };

function openScadLibraries(): Plugin {
  return {
    name: "ares-openscad-libraries",
    async buildStart() {
      await ensureOpenScadLibraries();
    },
  };
}

function handyModels(): Plugin {
  return {
    name: "ares-handy-models",
    buildStart() {
      ensureHandyModels();
    },
    configureServer() {
      ensureHandyModels();
    },
  };
}

const isolationHeaders = {
  "Cross-Origin-Opener-Policy": "same-origin",
  "Cross-Origin-Embedder-Policy": "require-corp",
  "Cross-Origin-Resource-Policy": "same-origin",
};

export default defineConfig({
  base: "./",
  plugins: [react(), openScadLibraries(), handyModels()],
  define: { ARES_VERSION: JSON.stringify(version) },
  worker: { format: "es" },
  // The lazily loaded Three.js viewport chunk is ~590 kB; the slicer itself ships as .wasm.
  build: { target: "es2022", chunkSizeWarningLimit: 650 },
  server: { port: 5173, headers: isolationHeaders },
  preview: { port: 4174, strictPort: true, headers: isolationHeaders },
});
