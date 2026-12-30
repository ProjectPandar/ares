import { cpSync, existsSync, readFileSync } from "node:fs";
import { resolve } from "node:path";
import { fileURLToPath } from "node:url";
import react from "@vitejs/plugin-react";
import { defineConfig, type Plugin } from "vite";
// @ts-expect-error untyped build script
import { ensureOpenScadLibraries } from "./scripts/pack-scad-libs.mjs";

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

const isolationHeaders = {
  "Cross-Origin-Opener-Policy": "same-origin",
  "Cross-Origin-Embedder-Policy": "require-corp",
  "Cross-Origin-Resource-Policy": "same-origin",
};

function bedAssets(): Plugin {
  let outDir = "";
  return {
    name: "ares-bed-assets",
    configResolved(config) {
      outDir = resolve(config.root, config.build.outDir);
    },
    closeBundle() {
      const source = fileURLToPath(new URL("../packages/ares-profiles/dist/files/", import.meta.url));
      if (existsSync(source)) cpSync(source, `${outDir}/files`, { recursive: true });
    },
  };
}

export default defineConfig({
  base: "./",
  plugins: [react(), openScadLibraries(), bedAssets()],
  define: { ARES_VERSION: JSON.stringify(version) },
  worker: { format: "es" },
  // The lazily loaded Three.js viewport chunk is ~590 kB; the slicer itself ships as .wasm.
  build: { target: "es2022", chunkSizeWarningLimit: 650 },
  server: { port: 5173, headers: isolationHeaders },
  preview: { port: 4174, strictPort: true, headers: isolationHeaders },
});
