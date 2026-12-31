import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { inflateRawSync } from "node:zlib";
import type { ConfigOptionDef } from "@ares-slicer/wasm";
import { expect, test } from "@playwright/test";
import { presetValueText } from "../app/src/sidebar/presetValueText";

interface NativeRow {
  key: string;
  old_raw: string;
  new_raw: string;
  old_text: string;
  new_text: string;
}

const definitions = new URL(
  "../../crates/ares-core/src/options/registry/definitions/print_config_def.json.deflate",
  import.meta.url,
);

/** `ConfigValueFormatter.cpp:73-319` for every option, from `tools/chain-probe/value-text.nix`. */
test("the texts of changed values equal the original for every option", () => {
  const binary = process.env.ARES_VALUE_TEXT_BIN;
  if (!binary) throw new Error("ARES_VALUE_TEXT_BIN is required for the value text oracle");
  const { options } = JSON.parse(inflateRawSync(readFileSync(definitions)).toString()) as {
    options: ConfigOptionDef[];
  };
  const defs = new Map(options.map((def) => [def.key, def]));
  const rows = execFileSync(binary, { input: '{"mode":"all"}\n', encoding: "utf8", maxBuffer: 64 * 1024 * 1024 })
    .split("\n")
    .filter(Boolean)
    .map((line) => JSON.parse(line) as NativeRow)
    .filter((row) => defs.has(row.key.split("#")[0]));
  expect(new Set(rows.map((row) => row.key.split("#")[0])).size).toBe(defs.size);
  const text = (row: NativeRow) => ({
    key: row.key,
    old: presetValueText(row.key, row.old_raw, defs),
    new: presetValueText(row.key, row.new_raw, defs),
  });
  expect(rows.map(text)).toEqual(rows.map((row) => ({ key: row.key, old: row.old_text, new: row.new_text })));
});
