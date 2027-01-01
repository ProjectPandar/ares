// Builds the E2E probe engine into target/web-e2e/panic-probe: crates/ares-wasm with the
// `panic-probe` feature, and the package worker bundled against that build's bindings, whose
// closure exports are numbered for its own module.
import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import { build } from "vite";
import { runWasmOpt } from "../packages/ares-wasm-js/scripts/wasm-opt.mjs";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
const outDir = `${repositoryRoot}target/web-e2e/panic-probe`;
// The same wasm-release profile as build-wasm.mjs, so ares-core is compiled only once.
const wasmEnv = {
  ...process.env,
  RUSTFLAGS: [process.env.RUSTFLAGS, "-C target-feature=+simd128"].filter(Boolean).join(" "),
};
const run = (command, args, env = process.env) =>
  execFileSync(command, args, { cwd: repositoryRoot, stdio: "inherit", env });

run(
  "cargo",
  [
    "build",
    "-p",
    "ares-wasm",
    "--target",
    "wasm32-unknown-unknown",
    "--profile",
    "wasm-release",
    "--features",
    "panic-probe",
  ],
  wasmEnv,
);
run("wasm-bindgen", [
  "--target",
  "web",
  "--omit-default-module-path",
  "--out-dir",
  outDir,
  "target/wasm32-unknown-unknown/wasm-release/ares_wasm.wasm",
]);
run(
  "cargo",
  ["build", "-p", "ares-cad", "--features", "wasm-bridge,trap-probe", "--target", "wasm32-unknown-unknown", "--profile", "wasm-release"],
  wasmEnv,
);
run("wasm-bindgen", [
  "--target",
  "web",
  "--omit-default-module-path",
  "--out-name",
  "ares_step",
  "--out-dir",
  outDir,
  "target/wasm32-unknown-unknown/wasm-release/ares_cad.wasm",
]);
runWasmOpt(`${outDir}/ares_wasm_bg.wasm`, repositoryRoot);
await build({
  configFile: false,
  publicDir: false,
  logLevel: "warn",
  resolve: { alias: [{ find: /^\.\/wasm\/ares_wasm\.js$/, replacement: `${outDir}/ares_wasm.js` }] },
  build: {
    outDir,
    emptyOutDir: false,
    lib: {
      entry: `${repositoryRoot}web/packages/ares-wasm-js/src/worker.ts`,
      formats: ["es"],
      fileName: () => "worker.js",
    },
  },
});
