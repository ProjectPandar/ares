import { describe, expect, test } from "bun:test";
import { spawnSync } from "node:child_process";
import { existsSync, readFileSync } from "node:fs";
import { inflateRawSync } from "node:zlib";

const { presetValueText } = await import("../app/src/sidebar/presetValueText.ts");

function oraclePath(name) {
  const path = process.env[name];
  if (path && existsSync(path)) return path;
  if (path) throw new Error(`${name}=${path} does not exist`);
  if (process.env.ARES_REQUIRE_ORCA === "1" || process.env.CI)
    throw new Error(`${name} is unset: the value-text comparison needs the pinned ConfigValueFormatter probe`);
  return null;
}
const binary = oraclePath("ARES_VALUE_TEXT_BIN");
const oracleTest = binary ? test : test.skip;
const deflate = readFileSync(
  new URL("../../crates/ares-core/src/options/registry/definitions/print_config_def.json.deflate", import.meta.url),
);
const defs = new Map(JSON.parse(inflateRawSync(deflate).toString()).options.map((def) => [def.key, def]));

describe("preset value text against the pinned ConfigValueFormatter.cpp", () => {
  oracleTest(
    "every option with two values and indexed/nil/empty cases matches the original",
    { timeout: 60_000 },
    () => {
      const run = spawnSync(binary, [], { input: '{"mode":"all"}\n', encoding: "utf8", maxBuffer: 64 * 1024 * 1024 });
      if (run.status !== 0) throw new Error(run.stderr || `value-text exited ${run.status}`);
      const rows = run.stdout
        .trim()
        .split("\n")
        .filter(Boolean)
        .map((line) => JSON.parse(line));
      let mismatches = 0;
      let compared = 0;
      const comparedOptions = new Set();
      for (const row of rows) {
        const def = defs.get(row.key.split("#")[0]);
        if (!def) continue;
        compared += 1;
        comparedOptions.add(def.key);
        const oldText = presetValueText(row.key, row.old_raw, defs);
        const newText = presetValueText(row.key, row.new_raw, defs);
        if (oldText !== row.old_text || newText !== row.new_text) {
          mismatches += 1;
          if (mismatches <= 20)
            console.log(
              `${row.key}: browser=${JSON.stringify([oldText, newText])} original=${JSON.stringify([row.old_text, row.new_text])}`,
            );
        }
      }
      console.log(
        `value-text comparison: ${comparedOptions.size} options, ${compared} cases, ${mismatches} mismatches`,
      );
      expect(comparedOptions.size).toBe(defs.size);
      expect(mismatches).toBe(0);
    },
  );
});
