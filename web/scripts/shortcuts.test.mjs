import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { SHORTCUT_SECTIONS, SHORTCUT_TABLE } from "../app/src/shortcuts/shortcutTable.ts";
import { IMPLEMENTED_SHORTCUTS } from "../app/src/shortcuts/implemented.ts";
import { readShortcutsSource } from "./shortcuts-source.mjs";
import {
  chordFromEvent,
  displayChord,
  displayParts,
  editsText,
  formatChord,
  isMenuAccelerator,
  isSystemShortcut,
  parseChord,
} from "../app/src/shortcuts/chords.ts";
import { CONTEXT_BITS, ShortcutRegistry, STEP_CTRL, STEP_SHIFT } from "../app/src/shortcuts/registry.ts";
import { cleanShortcutOverrides } from "../app/src/shortcuts/overrides.ts";
import { browserMayUseChord } from "../app/src/shortcuts/browserKeys.ts";
import { captureRejection, globalKeyAdvice, GLOBAL_KEY_RULE } from "../app/src/shortcuts/captureRules.ts";

const repo = fileURLToPath(new URL("../../", import.meta.url));
const orca = resolve(process.env.ORCA_SLICER_DIR ?? join(repo, "OrcaSlicer"));
const source = readShortcutsSource(orca);
const gapDoc = readFileSync(join(repo, "docs/architecture/web-shortcuts.md"), "utf8");
const gapSection = gapDoc.slice(gapDoc.indexOf("## Gap list") + "## Gap list".length).trim();
const gapIds = [...gapSection.matchAll(/^- `([A-Za-z0-9]+)` \(`[a-z0-9_]+`\)/gm)].map((m) => m[1]);

const chord = (text) => {
  const value = parseChord(text);
  assert(value, `parseChord(${text})`);
  return value;
};
const event = (overrides) => ({
  key: "",
  code: "",
  ctrlKey: false,
  metaKey: false,
  shiftKey: false,
  altKey: false,
  repeat: false,
  ...overrides,
});

test("generated shortcut table matches the original Shortcuts.cpp and gaps cover the rest", () => {
  assert.deepEqual(SHORTCUT_SECTIONS, source.sections);
  assert.equal(SHORTCUT_TABLE.length, source.rows.length);
  assert.deepEqual(
    SHORTCUT_TABLE.map(({ id, configKey, name, section, contexts, defaultChord, defaultMacChord, repeatable, modifierVariants }) => ({
      id, configKey, name, section, contexts: [...contexts], defaultChord, defaultMacChord, repeatable, modifierVariants,
    })),
    source.rows,
  );
  const sourceIds = source.rows.map((row) => row.id);
  const active = [...IMPLEMENTED_SHORTCUTS];
  assert.equal(new Set(active).size, active.length, "duplicate implemented shortcut id");
  assert.equal(new Set(gapIds).size, gapIds.length, "duplicate gap shortcut id");
  for (const id of active) assert(sourceIds.includes(id), `implemented id ${id} is not in Shortcuts.cpp`);
  const missing = sourceIds.filter((id) => !active.includes(id) && !gapIds.includes(id));
  assert.deepEqual(missing, [], "shortcut rows in neither the implemented table nor the gaps document");
  const both = sourceIds.filter((id) => active.includes(id) && gapIds.includes(id));
  assert.deepEqual(both, [], "shortcut rows in both implemented table and gaps document");
  const extra = gapIds.filter((id) => !sourceIds.includes(id));
  assert.deepEqual(extra, [], "gaps document ids not in Shortcuts.cpp");
});

test("chords parse, format and display like KeyChord", () => {
  assert.equal(formatChord(chord("ctrl+shift+s")), "Ctrl+Shift+S");
  assert.equal(formatChord(chord("Control+Alt+Left")), "Ctrl+Alt+Left");
  assert.equal(formatChord(chord("Cmd+,", true)), "Ctrl+,");
  assert.equal(formatChord(chord("Ctrl++")), "Ctrl++");
  assert.equal(formatChord(chord("+")), "+");
  assert.equal(formatChord(chord("Del")), "Del");
  assert.equal(formatChord(chord("Delete")), "Del");
  assert.equal(formatChord(chord("PageUp")), "PgUp");
  assert.equal(formatChord(chord("Option+F5")), "Alt+F5");
  assert.equal(parseChord("Shift+/"), null);
  assert.equal(parseChord("Bogus+A"), null);
  assert.equal(parseChord(""), null);
  assert.deepEqual(displayParts(chord("Ctrl+Shift+Left"), false), ["Ctrl", "Shift", "Arrow Left"]);
  assert.deepEqual(displayParts(chord("Ctrl+Shift+Left"), true), ["⌘", "Shift", "Arrow Left"]);
  assert.equal(displayChord(chord("Ctrl+,", true), true), "⌘+,");
  assert.equal(displayChord(chord("Alt+F5"), true), "⌥+F5");
  assert.equal(displayChord(chord("Backspace"), true), "Backspace");
  assert.equal(isMenuAccelerator(chord("?")), false);
  assert.equal(isMenuAccelerator(chord("Ctrl+?")), true);
  assert.equal(isMenuAccelerator(chord("F5")), true);
  assert.equal(isMenuAccelerator(chord("Space")), false);
  assert.equal(isMenuAccelerator(chord("Esc")), true);
  assert.equal(editsText(chord("A"), false), true);
  assert.equal(editsText(chord("Ctrl+C"), false), true);
  assert.equal(editsText(chord("Ctrl+S"), false), false);
  assert.equal(editsText(chord("Ctrl+Left"), false), true);
  assert.equal(editsText(chord("Alt+Left"), true), true);
  assert.equal(editsText(chord("RawCtrl+C"), true), true);
  assert.equal(isSystemShortcut(chord("Alt+F4"), true), true);
  assert.equal(isSystemShortcut(chord("Alt+Space"), true), true);
  assert.equal(isSystemShortcut(chord("Alt+F4"), false), false);
});

test("fromKeyboardEvent reads event.key, falls back to event.code and folds the numpad", () => {
  assert.equal(formatChord(chordFromEvent(event({ key: "a", code: "KeyA", ctrlKey: true }), false)), "Ctrl+A");
  assert.equal(formatChord(chordFromEvent(event({ key: "ф", code: "KeyA", ctrlKey: true }), false)), "Ctrl+A");
  assert.equal(formatChord(chordFromEvent(event({ key: "ф", code: "KeyA" }), false)), "A");
  assert.equal(formatChord(chordFromEvent(event({ key: "?", code: "Slash", shiftKey: true }), false)), "?");
  assert.equal(formatChord(chordFromEvent(event({ key: "+", code: "Equal", shiftKey: true }), false)), "+");
  assert.equal(formatChord(chordFromEvent(event({ key: "+", code: "NumpadAdd", shiftKey: true }), false)), "+");
  assert.equal(formatChord(chordFromEvent(event({ key: "-", code: "NumpadSubtract" }), false)), "-");
  assert.equal(formatChord(chordFromEvent(event({ key: "Unidentified", code: "Numpad7" }), false)), "7");
  assert.equal(formatChord(chordFromEvent(event({ key: "Unidentified", code: "NumpadEnter", ctrlKey: true }), false)), "Ctrl+Enter");
  assert.equal(chordFromEvent(event({ key: "Shift", code: "ShiftLeft", shiftKey: true }), false), null);
  assert.equal(formatChord(chordFromEvent(event({ key: "s", code: "KeyS", metaKey: true }), true)), "Ctrl+S");
  assert.equal(formatChord(chordFromEvent(event({ key: "Tab", code: "Tab", ctrlKey: true }), true)), "RawCtrl+Tab");
  assert.equal(formatChord(chordFromEvent(event({ key: "Tab", code: "Tab", ctrlKey: true }), false)), "Ctrl+Tab");
  assert.equal(formatChord(chordFromEvent(event({ key: "1", code: "Digit1", altKey: true }), false)), "Alt+1");
  assert.equal(formatChord(chordFromEvent(event({ key: "ArrowLeft", code: "Numpad4" }), false)), "Left");
  assert.equal(formatChord(chordFromEvent(event({ key: "ArrowRight", code: "Numpad6" }), false)), "Right");
  assert.equal(formatChord(chordFromEvent(event({ key: "ArrowUp", code: "Numpad8" }), false)), "Up");
  assert.equal(formatChord(chordFromEvent(event({ key: "ArrowDown", code: "Numpad2" }), false)), "Down");
  assert.equal(formatChord(chordFromEvent(event({ key: "Insert", code: "Numpad0" }), false)), "Ins");
  assert.equal(formatChord(chordFromEvent(event({ key: "Delete", code: "NumpadDecimal" }), false)), "Del");
  assert.equal(formatChord(chordFromEvent(event({ key: "PageUp", code: "Numpad9" }), false)), "PgUp");
  assert.equal(formatChord(chordFromEvent(event({ key: "PageDown", code: "Numpad3" }), false)), "PgDn");
  assert.equal(formatChord(chordFromEvent(event({ key: "Escape", code: "NumpadDecimal" }), false)), "Esc");
  assert.equal(formatChord(chordFromEvent(event({ key: "ф", code: "Digit2" }), false)), "2");
});

test("registry defaults, lookup, step matching, conflicts and owners", () => {
  const win = new ShortcutRegistry({ platform: "other" });
  const mac = new ShortcutRegistry({ platform: "mac" });
  assert.equal(formatChord(win.binding("Preferences")), "Ctrl+P");
  assert.equal(formatChord(mac.binding("Preferences")), "Ctrl+,");
  assert.equal(formatChord(win.binding("DeleteSelected")), "Del");
  assert.equal(formatChord(mac.binding("DeleteSelected")), "Backspace");
  assert.equal(formatChord(win.binding("Mouse3DSettings")), "Ctrl+M");
  assert.equal(formatChord(mac.binding("Mouse3DSettings")), "Ctrl+Shift+M");
  assert.equal(formatChord(mac.binding("TabNext")), "RawCtrl+Tab");
  assert.equal(formatChord(win.binding("TabNext")), "Ctrl+Tab");
  assert.equal(win.lookup("Global", chord("Ctrl+N")), "NewProject");
  assert.equal(win.lookup("Plater", chord("Ctrl+N")), null);
  assert.equal(win.lookup("Plater", chord("A")), "Arrange");
  assert.equal(win.lookup("ObjectList", chord("Ctrl+A")), "SelectAll");
  assert.equal(win.lookup("ObjectList", chord("D")), "ToggleAutoDrop");
  assert.equal(win.lookup("Plater", chord("D")), "GizmoDisplacement");
  assert.equal(win.lookup("ObjectList", chord("Del")), "DeleteSelected");
  assert.equal(mac.lookup("ObjectList", chord("Backspace")), "DeleteSelected");
  assert.deepEqual(win.match("Plater", chord("Left")), { id: "MoveSelectionLeft", stepModifiers: 0 });
  assert.deepEqual(win.match("Plater", chord("Shift+Left")), { id: "MoveSelectionLeft", stepModifiers: STEP_SHIFT });
  assert.deepEqual(win.match("Plater", chord("Ctrl+Left")), { id: "MoveSelectionLeft", stepModifiers: STEP_CTRL });
  assert.deepEqual(win.match("Plater", chord("Ctrl+Shift+Left")), {
    id: "MoveSelectionLeft",
    stepModifiers: STEP_SHIFT | STEP_CTRL,
  });
  assert.deepEqual(win.match("Preview", chord("Shift+Up")), { id: "LayerSliderUp", stepModifiers: STEP_SHIFT });
  assert.deepEqual(win.conflicts("ArrangePlate", chord("Q")), ["Orient"]);
  assert.deepEqual(win.conflicts("Arrange", chord("Q")), ["Orient"]);
  assert.deepEqual(win.conflicts("Orient", chord("A")), ["Arrange"]);
  assert.equal(win.stepOwner("Arrange", chord("Shift+Left")), "MoveSelectionLeft");
  assert.equal(win.stepOwner("Arrange", chord("Ctrl+Left")), "MoveSelectionLeft");
  assert.equal(win.stepOwner("Arrange", chord("Ctrl+Shift+Left")), null);
  assert.equal(CONTEXT_BITS.Global, 1);
  assert.equal(CONTEXT_BITS.Painting, 16);
});

test("registry bind, reset, load, save and per-key cleaning", () => {
  const registry = new ShortcutRegistry({ platform: "other" });
  registry.bind("Arrange", chord("Ctrl+Alt+A"));
  assert.equal(registry.isCustomized("Arrange"), true);
  assert.equal(formatChord(registry.binding("Arrange")), "Ctrl+Alt+A");
  assert.deepEqual(registry.save(), { arrange: "Ctrl+Alt+A" });
  registry.bind("Arrange", chord("A"));
  assert.equal(registry.isCustomized("Arrange"), false);
  assert.deepEqual(registry.save(), {});
  registry.bind("Arrange", null);
  assert.equal(registry.binding("Arrange"), null);
  assert.deepEqual(registry.save(), { arrange: "none" });
  assert.equal(registry.lookup("Plater", chord("A")), null);
  registry.reset("Arrange");
  assert.equal(registry.isCustomized("Arrange"), false);
  assert.equal(formatChord(registry.binding("Arrange")), "A");

  const loaded = new ShortcutRegistry({ platform: "other" });
  loaded.load({
    new_project: "Ctrl+Alt+N",
    save_project: "none",
    preferences: "B",
    undo: "bogus",
    unknown_row: "Ctrl+Alt+U",
  });
  assert.equal(formatChord(loaded.binding("NewProject")), "Ctrl+Alt+N");
  assert.equal(loaded.binding("SaveProject"), null);
  assert.equal(formatChord(loaded.binding("Preferences")), "Ctrl+P");
  assert.equal(formatChord(loaded.binding("Undo")), "Ctrl+Z");
  assert.equal(loaded.isCustomized("Preferences"), false);
  assert.deepEqual(loaded.save(), { new_project: "Ctrl+Alt+N", save_project: "none" });
  loaded.resetAll();
  assert.deepEqual(loaded.save(), {});

  assert.deepEqual(
    cleanShortcutOverrides({
      new_project: "cmd+alt+n",
      save_project: "none",
      preferences: "B",
      undo: "bogus",
      unknown_row: "Ctrl+Alt+U",
    }),
    { new_project: "Ctrl+Alt+N", save_project: "none" },
  );
  assert.deepEqual(cleanShortcutOverrides("bad"), {});
});

test("browser note list and capture refusal rules", () => {
  assert.equal(browserMayUseChord(chord("Ctrl+N")), true);
  assert.equal(browserMayUseChord(chord("F5")), true);
  assert.equal(browserMayUseChord(chord("Ctrl+Shift+Z")), false);
  assert.equal(browserMayUseChord(null), false);

  const win = new ShortcutRegistry({ platform: "other" });
  assert.equal(captureRejection(win, "Arrange", chord("B"), false), null);
  assert.equal(captureRejection(win, "Preferences", chord("B"), false), GLOBAL_KEY_RULE + "\n" + globalKeyAdvice(false));
  assert.equal(captureRejection(win, "Preferences", chord("Ctrl+Alt+P"), false), null);
  assert.equal(
    captureRejection(win, "Arrange", chord("Shift+Left"), false),
    "Shift and Ctrl with this key belong to Move selection 10mm in negative X direction and cannot be assigned.",
  );
  assert.equal(captureRejection(win, "Arrange", chord("Alt+F4"), true), "The system uses this shortcut, so it cannot be assigned.");
  assert.equal(captureRejection(win, "Arrange", chord("Alt+F4"), false), null);
  const mac = new ShortcutRegistry({ platform: "mac" });
  assert.equal(captureRejection(mac, "Preferences", chord("B"), false), GLOBAL_KEY_RULE + "\n" + globalKeyAdvice(true));
});
