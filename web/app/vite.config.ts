import { cpSync, existsSync, readFileSync } from "node:fs";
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

// resources/<folder> is the single source of bundled model files; copy it next to the built
// page so the browser fetches only the chosen model, never in the WASM bundle.
function resourceAssets(folder: string): Plugin {
  const source = new URL(`../../OrcaSlicer/resources/${folder}/`, import.meta.url);
  const target = new URL(`./dist/${folder}/`, import.meta.url);
  const requireSource = () => {
    if (!existsSync(source)) throw new Error(`Missing resources folder: ${fileURLToPath(source)}`);
  };
  return {
    name: `ares-${folder}-assets`,
    buildStart() {
      requireSource();
    },
    configureServer(server) {
      server.middlewares.use(`/${folder}`, (request, response, next) => {
        const relative = decodeURIComponent((request.url ?? "").split("?")[0]).replace(/^\/+/, "");
        const file = new URL(relative, source);
        if (!file.pathname.startsWith(source.pathname) || !existsSync(file)) return next();
        response.setHeader("Content-Type", "application/octet-stream");
        response.end(readFileSync(file));
      });
    },
    closeBundle() {
      requireSource();
      cpSync(source, target, { recursive: true });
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
  plugins: [react(), openScadLibraries(), resourceAssets("calib"), resourceAssets("handy_models")],
  define: { ARES_VERSION: JSON.stringify(version) },
  worker: { format: "es" },
  // The lazily loaded Three.js viewport chunk is ~590 kB; the slicer itself ships as .wasm.
  build: { target: "es2022", chunkSizeWarningLimit: 650 },
  server: { port: 5173, headers: isolationHeaders },
  preview: { port: 4174, strictPort: true, headers: isolationHeaders },
});
