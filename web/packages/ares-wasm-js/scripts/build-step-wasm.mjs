// Builds crates/ares-cad for wasm32 with the wasm-bindgen bridge and runs
// wasm-bindgen into ./src/wasm as a second, lazily fetched module.
import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";

const repositoryRoot = fileURLToPath(new URL("../../../../", import.meta.url));
const outDir = fileURLToPath(new URL("../src/wasm/", import.meta.url));
const wasmEnv = {
  ...process.env,
  RUSTFLAGS: [process.env.RUSTFLAGS, "-C target-feature=+simd128"].filter(Boolean).join(" "),
};
const run = (command, args, env = process.env) =>
  execFileSync(command, args, { cwd: repositoryRoot, stdio: "inherit", env });

export function buildStepWasm() {
  run(
    "cargo",
    [
      "build",
      "-p",
      "ares-cad",
      "--features",
      "wasm-bridge",
      "--target",
      "wasm32-unknown-unknown",
      "--profile",
      "wasm-release",
    ],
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
}

if (process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1]) buildStepWasm();
