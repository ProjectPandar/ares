// Prototype only (TODO 791): threaded wasm engine with the release flags.
import { execFileSync } from "node:child_process";
import { mkdirSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const repositoryRoot = fileURLToPath(new URL("../../../../", import.meta.url));
const outDir = process.argv[2] ?? fileURLToPath(new URL("../src/wasm-threads/", import.meta.url));
mkdirSync(outDir, { recursive: true });
const rustupHome = process.env.RUSTUP_HOME ?? "";
const toolchainBin = join(rustupHome, "toolchains", "1.99.0-x86_64-unknown-linux-gnu", "bin");
const targetDir = process.env.CARGO_TARGET_DIR ?? join(repositoryRoot, "target");
const wasmFile = join(targetDir, "wasm32-unknown-unknown", "wasm-release", "ares_wasm.wasm");
const wasmEnv = {
  ...process.env,
  RUSTUP_HOME: rustupHome,
  RUSTC: join(toolchainBin, "rustc"),
  PATH: `${toolchainBin}:${process.env.PATH ?? ""}`,
  RUSTC_BOOTSTRAP: "1",
  RUSTFLAGS: [
    process.env.RUSTFLAGS,
    "-C target-feature=+simd128",
    "-C target-feature=+atomics,+bulk-memory",
    "-C link-arg=-zstack-size=4194304",
    "-C link-arg=--shared-memory",
    "-C link-arg=--max-memory=4294967296",
    "-C link-arg=--import-memory",
    "-C link-arg=--export=__wasm_init_tls",
    "-C link-arg=--export=__tls_size",
    "-C link-arg=--export=__tls_align",
    "-C link-arg=--export=__tls_base",
    "-C link-arg=--export=__heap_base",
  ]
    .filter(Boolean)
    .join(" "),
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
    process.env.ARES_WASM_FEATURES ?? "wasm-threads",
    "-Zbuild-std=std,panic_abort",
  ],
  wasmEnv,
);
run("wasm-bindgen", ["--target", "web", "--omit-default-module-path", "--out-dir", outDir, wasmFile]);
