import { cpSync, existsSync, readFileSync } from "node:fs";
import { resolve } from "node:path";
import { fileURLToPath } from "node:url";
import react from "@vitejs/plugin-react";
import { defineConfig, type Plugin } from "vite";
// @ts-expect-error untyped build script
import { ensureOpenScadLibraries } from "./scripts/pack-scad-libs.mjs";
// @ts-expect-error untyped build script
import { ensureEmbossFonts } from "./scripts/pack-emboss-fonts.mjs";

// The release version: package.json's, which every batch release bumps.
const { version } = JSON.parse(readFileSync(new URL("./package.json", import.meta.url), "utf8")) as { version: string };

// resources/calib is the single source of the calibration models; copy it next to the built page
// so the browser fetches only the model of the calibration the user starts (never in the WASM bundle).
function calibrationAssets(): Plugin {
  const source = new URL("../../OrcaSlicer/resources/calib/", import.meta.url);
  return {
    name: "ares-calibration-assets",
    configureServer(server) {
      server.middlewares.use("/calib", (request, response, next) => {
        const relative = decodeURIComponent((request.url ?? "").split("?")[0]).replace(/^\/+/, "");
        const file = new URL(relative, source);
        if (!file.pathname.startsWith(source.pathname) || !existsSync(file)) return next();
        response.setHeader("Content-Type", "application/octet-stream");
        response.end(readFileSync(file));
      });
    },
    closeBundle() {
      if (existsSync(source)) cpSync(source, new URL("./dist/calib/", import.meta.url), { recursive: true });
    },
  };
}

function openScadLibraries(): Plugin {
  return {
    name: "ares-openscad-libraries",
    async buildStart() {
      await ensureOpenScadLibraries();
    },
  };
}

function handyAssets(): Plugin {
  const source = new URL("../../OrcaSlicer/resources/handy_models/", import.meta.url);
  const target = new URL("./dist/handy_models/", import.meta.url);
  return {
    name: "ares-handy-assets",
    buildStart() {
      if (!existsSync(source)) throw new Error(`Missing resources folder: ${fileURLToPath(source)}`);
    },
    configureServer(server) {
      server.middlewares.use("/handy_models", (request, response, next) => {
        const relative = decodeURIComponent((request.url ?? "").split("?")[0]).replace(/^\/+/, "");
        const file = new URL(relative, source);
        if (!file.pathname.startsWith(source.pathname) || !existsSync(file)) return next();
        response.setHeader("Content-Type", "application/octet-stream");
        response.end(readFileSync(file));
      });
    },
    closeBundle() {
      if (!existsSync(source)) throw new Error(`Missing resources folder: ${fileURLToPath(source)}`);
      cpSync(source, target, { recursive: true });
    },
  };
}

function embossFonts(): Plugin {
  return {
    name: "ares-emboss-fonts",
    async buildStart() {
      ensureEmbossFonts();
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
  plugins: [react(), openScadLibraries(), embossFonts(), calibrationAssets(), handyAssets(), bedAssets()],
  define: { ARES_VERSION: JSON.stringify(version) },
  worker: { format: "es" },
  // The lazily loaded Three.js viewport chunk is ~590 kB; the slicer itself ships as .wasm.
  build: { target: "es2022", chunkSizeWarningLimit: 650 },
  server: { port: 5173, headers: isolationHeaders },
  preview: { port: 4174, strictPort: true, headers: isolationHeaders },
});
