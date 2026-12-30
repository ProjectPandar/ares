// Builds crates/ares-wasm for wasm32 and runs wasm-bindgen into ./src/wasm.
import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";

const repositoryRoot = fileURLToPath(new URL("../../../../", import.meta.url));
const outDir = fileURLToPath(new URL("../src/wasm/", import.meta.url));
// Cloudflare Pages refuses files above 25 MiB; the wasm-release profile keeps the engine small.
// The saved-project export path is close to wasm-ld's 1 MiB default stack; give it 4 MiB.
const wasmEnv = {
  ...process.env,
  RUSTFLAGS: [process.env.RUSTFLAGS, "-C target-feature=+simd128", "-C link-arg=-zstack-size=4194304"]
    .filter(Boolean)
    .join(" "),
};
const run = (command, args, env = process.env) =>
  execFileSync(command, args, { cwd: repositoryRoot, stdio: "inherit", env });

run("bash", ["scripts/gen-fixtures"]);
run("cargo", ["build", "-p", "ares-wasm", "--target", "wasm32-unknown-unknown", "--profile", "wasm-release"], wasmEnv);
run("wasm-bindgen", [
  "--target",
  "web",
  "--omit-default-module-path",
  "--out-dir",
  outDir,
  "target/wasm32-unknown-unknown/wasm-release/ares_wasm.wasm",
]);
