// Regenerate the synthetic guests with `node generate-guests.mjs` and WABT on PATH.
import { execFileSync } from "node:child_process";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const loop = "loop $spin br $spin end unreachable";
const unchanged = "i64.const -1";
const alloc = "i32.const 1024";
const mark = "\n; grew guest memory\n";
const boundMark = String.raw`(data (i32.const 0) "\0a; guest ran\0a")`;
const appendAtBound = `
  local.get $ptr local.get $len i32.add i32.const 0 i32.const 13 memory.copy
  local.get $ptr i64.extend_i32_u i64.const 32 i64.shl
  local.get $len i32.const 13 i32.add i64.extend_i32_u i64.or`;
const recursion = (depth) => `
  (func $recurse (param $n i32) (result i64)
    ${"i64.const 1 ".repeat(123)}
    local.get $n
    if (result i64)
      local.get $n i32.const 1 i32.sub call $recurse
    else
      i64.const 0
    end
    ${"i64.add ".repeat(123)})
  (func $start (result i64) i32.const ${depth - 3} call $recurse)`;
const frames = (blocks) => `${"block ".repeat(blocks)}${"end ".repeat(blocks)}`;
const slots = (operands) => `${"i32.const 0 ".repeat(operands)}${"drop ".repeat(operands)}${unchanged}`;

const dir = fileURLToPath(new URL(".", import.meta.url));
const scratch = mkdtempSync(join(tmpdir(), "ares-plugin-fixture-"));
const wat = join(scratch, "guest.wat");
const emit = (name, allocator, process, extra = "") => {
  writeFileSync(
    wat,
    `(module
  (memory (export "memory") 16)
  (func (export "ares_alloc_v1") (param i32) (result i32) ${allocator})
  (func (export "ares_gcode_post_process_v1")
    (param $ptr i32) (param $len i32) (param i32) (param i32) (result i64)
    ${process})
  ${extra})\n`,
  );
  execFileSync(processCompiler, [wat, "-o", join(dir, `${name}.wasm`)]);
};
const processCompiler = process.argv[2] ?? "wat2wasm";

try {
  emit("alloc-fuel", loop, unchanged);
  emit("hook-fuel", alloc, loop);
  emit("bad-result-range", alloc, "i64.const -4294967295");
  emit(
    "grow-memory",
    "i32.const 16 memory.grow i32.const 16 i32.ne if unreachable end i32.const 1048576",
    `
    i32.const 16 memory.grow i32.const 32 i32.ne if unreachable end
    i32.const 2097152 local.get $ptr local.get $len memory.copy
    i32.const 2097152 local.get $len i32.add i32.const 0 i32.const ${mark.length} memory.copy
    i64.const 9007199254740992
    local.get $len i32.const ${mark.length} i32.add i64.extend_i32_u i64.or`,
    String.raw`(data (i32.const 0) "\0a; grew guest memory\0a")`,
  );
  for (const depth of [32, 33]) {
    emit(
      `depth-${depth}`,
      "call $start drop i32.const 1024",
      `call $start drop ${appendAtBound}`,
      `${recursion(depth)} ${boundMark}`,
    );
  }
  emit(
    "at-static-limits",
    alloc,
    `call $frames call $slots drop ${appendAtBound}`,
    `
    (func $frames ${frames(127)})
    (func $slots (result i64) ${slots(128)})
    ${boundMark}`,
  );
  emit("excess-slots", alloc, unchanged, `(func (param i32) (result i64) (local i32) ${slots(127)})`);
  emit("excess-frames", alloc, unchanged, `(func ${frames(128)})`);
} finally {
  rmSync(scratch, { recursive: true, force: true });
}
