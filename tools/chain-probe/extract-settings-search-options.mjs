// Generates the 2.5.5 settings-search catalog and query set from the generated
// PrintConfigDef export and the layout TS files, and cuts the original
// fts_fuzzy_match.h / ASCIIFolding.cpp fold function for the detached probe.
// Usage: node extract-settings-search-options.mjs --orca <src> --configdef <file>
//   --process <processLayout.ts> --presets <presetLayout.ts> --out <dir>
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { inflateRawSync } from "node:zlib";

const args = Object.fromEntries(
  process.argv.slice(2).reduce((pairs, item, index, all) => {
    if (item.startsWith("--")) pairs.push([item.slice(2), all[index + 1]]);
    return pairs;
  }, []),
);
const out = args.out;
mkdirSync(join(out, "GUI"), { recursive: true });
mkdirSync(join(out, "Utils"), { recursive: true });

// Cut original fuzzy-match header and fold_to_ascii implementation.
const fts = readFileSync(join(args.orca, "src/slic3r/GUI/fts_fuzzy_match.h"), "utf8");
writeFileSync(join(out, "GUI/fts_fuzzy_match.h"), fts);
const foldHeader = readFileSync(join(args.orca, "src/slic3r/Utils/ASCIIFolding.hpp"), "utf8");
writeFileSync(join(out, "Utils/ASCIIFolding.hpp"), foldHeader);
const foldCpp = readFileSync(join(args.orca, "src/slic3r/Utils/ASCIIFolding.cpp"), "utf8");
const start = foldCpp.indexOf("wchar_t* fold_to_ascii(wchar_t c, wchar_t *out)");
const end = foldCpp.indexOf("static void fold_to_ascii(", start);
if (start < 0 || end < 0) throw new Error("fold_to_ascii not found in upstream ASCIIFolding.cpp");
writeFileSync(
  join(out, "Utils/ASCIIFolding_fold.cpp"),
  `#include "ASCIIFolding.hpp"\n#include <cstddef>\nnamespace Slic3r {\n${foldCpp.slice(start, end)}}\n`,
);

// Parse layout modules (generated TS object literals) without a TS toolchain.
async function loadLayout(path) {
  const text = readFileSync(path, "utf8")
    .replace(/^import .*$/gm, "")
    .replace(/export const (\w+): LayoutPage\[\] =/g, "export const $1 =");
  return import(`data:text/javascript;base64,${Buffer.from(text).toString("base64")}`);
}
const processMod = await loadLayout(args.process);
const presets = await loadLayout(args.presets);

const configDef = JSON.parse(
  inflateRawSync(readFileSync(args.configdef)).toString("utf8"),
);
const defs = new Map(configDef.options.map((def) => [def.key, def]));

function layoutEntries(kind, pages) {
  const entries = [];
  for (const page of pages) {
    for (const group of page.groups) {
      for (const row of group.rows) {
        if (row.kind === "separator") continue;
        const options = row.kind === "line" ? row.options : [row];
        for (const option of options) {
          const def = defs.get(option.key);
          const label = def?.full_label || def?.label || option.label || row.label || option.key;
          const line = row.kind === "line" ? row.label : row.label || def?.label || option.key;
          entries.push({
            key: option.key,
            kind,
            label,
            group: group.title,
            category: page.title,
            line,
            mode: def?.mode ?? row.mode ?? option.mode ?? "simple",
            tooltip: def?.tooltip ?? "",
            extruder: kind === "printer" && page.title === "Extruder",
          });
        }
      }
    }
  }
  return entries;
}

const catalog = {
  extruderCount: 1,
  entries: [
    ...layoutEntries("process", processMod.PROCESS_PAGES),
    ...layoutEntries("filament", presets.FILAMENT_PAGES),
    ...layoutEntries("printer", presets.PRINTER_PAGES),
  ],
};
writeFileSync(join(out, "catalog.json"), JSON.stringify(catalog));

// Deterministic query categories (>= 200 queries).
const queries = [];
const seen = new Set();
const add = (query, category, mode = "expert", kind = "all") => {
  const key = `${query}\u0000${category}\u0000${mode}\u0000${kind}`;
  if (seen.has(key)) return;
  seen.add(key);
  queries.push({ query, category, mode, kind });
};
const words = [...new Set(
  catalog.entries.flatMap((entry) =>
    [...entry.label.matchAll(/[A-Za-z][A-Za-z0-9']*/g)].map((match) => match[0]).filter((word) => word.length >= 3),
  ),
)].sort();
add("", "empty");
add("   ", "whitespace");
for (const word of words.slice(0, 80)) add(word, "whole-word");
const initials = [...new Set(
  catalog.entries
    .map((entry) => entry.label.split(/\s+/).map((word) => word[0]).filter(Boolean).join("").toLowerCase())
    .filter((value) => value.length >= 2 && value.length <= 8),
)].sort();
for (const value of initials.slice(0, 30)) add(value, "initials");
for (const [index, word] of words.slice(0, 36).entries()) {
  const typo =
    index % 3 === 0 ? word.slice(0, 1) + word.slice(2) :
    index % 3 === 1 ? word.slice(0, 1) + word.slice(2) + word.slice(1, 2) :
    word.slice(0, -1) + (word.endsWith("e") ? "a" : "e");
  add(typo, "typo");
}
const keys = [...new Set(catalog.entries.map((entry) => entry.key))].sort();
for (const key of keys.slice(0, 45)) add(key, "key");
const groups = [...new Set(catalog.entries.map((entry) => entry.group))].sort();
for (const group of groups.slice(0, 25)) add(group, "group");
for (const letter of "abcdefghijklmnopqrstuvwxyz") add(letter, "one-letter");
for (const value of [
  "über", "uber", "Größe", "große", "café", "cafe", "naïve", "naiive", "°C", "℃",
  "±", "→", "Слой", "测试", "é", "e", "ü", "u", "ß", "ss", "Ångström", "Angstrom",
  "résumé", "resume", "piñata", "pinata", "smörgås", "smorgas", "Ø", "O",
]) add(value, "unicode");
for (let index = 0; index + 1 < Math.min(words.length, 40); index += 2) {
  add(`${words[index]} ${words[index + 1]}`, "multiword");
}
for (const entry of catalog.entries.filter((item) => item.label.includes(" ")).slice(0, 30)) {
  add(entry.label.split(/\s+/).slice(0, 2).join(" "), "multiword");
}
// Mode/type filter witnesses across the same query list.
for (const [index, word] of words.slice(0, 10).entries()) {
  add(word, "mode-simple", "simple", "all");
  add(word, "type-process", "expert", "process");
  add(word, "type-printer", "advanced", "printer");
  if (index % 2 === 0) add(word, "type-filament", "simple", "filament");
}
if (queries.length < 200) throw new Error(`only ${queries.length} queries generated`);
writeFileSync(join(out, "queries.json"), JSON.stringify({ queries }));
console.log(`catalog=${catalog.entries.length} queries=${queries.length} unique=${new Set(queries.map((q) => q.query)).size}`);
