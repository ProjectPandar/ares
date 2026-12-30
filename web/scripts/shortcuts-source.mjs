// Reads the 2.5.5 ShortcutRegistry table from OrcaSlicer/src/slic3r/GUI/Shortcuts.cpp.
// Used by extract-shortcuts.mjs (generator) and the source-verification unit test.
import { readFileSync } from "node:fs";
import { join } from "node:path";

export const SHORTCUT_SOURCE = "src/slic3r/GUI/Shortcuts.cpp";

const CONTEXT_ORDER = ["Global", "Plater", "Preview", "ObjectList", "Painting"];
const CONTEXTS = {
  GLOBAL: ["Global"],
  PLATER: ["Plater"],
  PREVIEW: ["Preview"],
  OBJECT_LIST: ["ObjectList"],
  PAINTING: ["Painting"],
  CANVAS: ["Plater", "Preview"],
};

const KEY_NAMES = {
  WXK_BACK: "Backspace",
  WXK_TAB: "Tab",
  WXK_RETURN: "Enter",
  WXK_ESCAPE: "Esc",
  WXK_SPACE: "Space",
  WXK_DELETE: "Del",
  WXK_INSERT: "Ins",
  WXK_HOME: "Home",
  WXK_END: "End",
  WXK_PAGEUP: "PgUp",
  WXK_PAGEDOWN: "PgDn",
  WXK_LEFT: "Left",
  WXK_RIGHT: "Right",
  WXK_UP: "Up",
  WXK_DOWN: "Down",
};

function splitTopLevel(text) {
  const args = [];
  let start = 0;
  let depth = 0;
  let quote = "";
  for (let i = 0; i < text.length; i++) {
    const ch = text[i];
    if (quote) {
      if (ch === "\\") i++;
      else if (ch === quote) quote = "";
      continue;
    }
    if (ch === '"' || ch === "'") quote = ch;
    else if (ch === "(" || ch === "{" || ch === "[") depth++;
    else if (ch === ")" || ch === "}" || ch === "]") depth--;
    else if (ch === "," && depth === 0) {
      args.push(text.slice(start, i).trim());
      start = i + 1;
    }
  }
  args.push(text.slice(start).trim());
  return args;
}

function quoted(text) {
  const m = text.match(/"((?:[^"\\]|\\.)*)"/);
  return m ? m[1].replace(/\\"/g, '"').replace(/\\\\/g, "\\") : "";
}

function platformConstants(cpp, apple) {
  const block = cpp.match(/#ifdef __APPLE__([\s\S]*?)#else([\s\S]*?)#endif/);
  if (!block) throw new Error("Apple/other platform block not found");
  const source = apple ? block[1] : block[2];
  const constants = {};
  for (const m of source.matchAll(/constexpr\s+KeyChord\s+(\w+)\{([^}]*)\};/g)) constants[m[1]] = m[2].trim();
  return constants;
}

function keyName(token) {
  const trimmed = token.trim();
  const ch = trimmed.match(/^'(.)'$/);
  if (ch) {
    const value = ch[1];
    return value >= "a" && value <= "z" ? value.toUpperCase() : value;
  }
  if (KEY_NAMES[trimmed]) return KEY_NAMES[trimmed];
  const fn = trimmed.match(/^WXK_F(\d+)$/);
  if (fn) return `F${fn[1]}`;
  throw new Error(`Unknown shortcut key ${trimmed}`);
}

function modifiers(expr) {
  const mods = new Set();
  const parts = expr.split("|").map((part) => part.trim());
  for (const part of parts) {
    if (part === "CTRL" || part === "wxMOD_CONTROL") mods.add("Ctrl");
    else if (part === "SHIFT" || part === "wxMOD_SHIFT") mods.add("Shift");
    else if (part === "ALT" || part === "wxMOD_ALT") mods.add("Alt");
    else if (part === "RAW_CONTROL" || part === "wxMOD_RAW_CONTROL") mods.add("RawCtrl");
  }
  return ["Ctrl", "Shift", "Alt", "RawCtrl"].filter((mod) => mods.has(mod));
}

function chord(expression, constants) {
  let expr = expression.trim();
  if (constants[expr] !== undefined) expr = constants[expr];
  const inner = expr.replace(/^\{|\}$/g, "").trim();
  if (!inner) return "";
  const parts = splitTopLevel(inner);
  const key = keyName(parts[0]);
  let modText = (parts[1] ?? "").trim();
  if (modText === "CTRL_SHIFT") modText = "CTRL | SHIFT";
  return [...modifiers(modText), key].join("+");
}

function contexts(expression) {
  const names = new Set();
  for (const token of expression.split("|").map((part) => part.trim())) {
    if (!CONTEXTS[token]) throw new Error(`Unknown shortcut context ${token}`);
    for (const name of CONTEXTS[token]) names.add(name);
  }
  return CONTEXT_ORDER.filter((name) => names.has(name));
}

export function parseShortcutsSource(cpp) {
  const winConstants = platformConstants(cpp, false);
  const macConstants = platformConstants(cpp, true);
  const tableText = cpp.match(/shortcut_table\s*=\s*\{\{([\s\S]*?)\n\}\};/)?.[1];
  if (!tableText) throw new Error("shortcut_table not found");
  const rows = [];
  for (const line of tableText.split("\n")) {
    const macro = line.match(/^\s*(SHORTCUT|REPEATING|STEPPING)\((.*)\),?\s*$/);
    if (!macro) continue;
    const args = splitTopLevel(macro[2]);
    if (args.length !== 5) throw new Error(`Unexpected shortcut row: ${line}`);
    const kind = macro[1];
    rows.push({
      id: args[0],
      configKey: quoted(args[1]),
      name: quoted(args[2]),
      contexts: contexts(args[3]),
      defaultChord: chord(args[4], winConstants),
      defaultMacChord: chord(args[4], macConstants),
      repeatable: kind !== "SHORTCUT",
      modifierVariants: kind === "STEPPING",
    });
  }
  const sectionText = cpp.match(/section_table\s*=\s*\{\{([\s\S]*?)\n\}\};/)?.[1];
  if (!sectionText) throw new Error("section_table not found");
  const sections = [];
  for (const m of sectionText.matchAll(/\{\s*Shortcut::(\w+),\s*L\("([^"]+)"\)\s*\}/g)) {
    const first = rows.findIndex((row) => row.id === m[1]);
    if (first < 0) throw new Error(`Unknown first shortcut ${m[1]}`);
    sections.push({ first, name: m[2] });
  }
  for (let i = 0; i < rows.length; i++) {
    let section = sections[0].name;
    for (const candidate of sections) if (candidate.first <= i) section = candidate.name;
    rows[i].section = section;
  }
  return { sections: sections.map((s) => s.name), rows };
}

export function readShortcutsSource(orcaDir) {
  return parseShortcutsSource(readFileSync(join(orcaDir, SHORTCUT_SOURCE), "utf8"));
}
