/**
 * KeyChord port (`KeyChord.cpp/.hpp`) for browser KeyboardEvents.
 *
 * Event fields: printable characters and named special keys come from `event.key`.
 * Letters and digits fall back to `event.code` (`KeyA`..`KeyZ`, `Digit0`..`Digit9`)
 * when `event.key` is not ASCII, so shortcuts keep working on non-Latin layouts.
 * Numpad add/subtract always map to `+`/`-`, and the remaining numpad codes fold
 * onto their main-keyboard counterparts, as `KeyChord::from_event` does.
 */
export type Platform = "mac" | "other";

export interface KeyChord {
  key: string;
  ctrl: boolean;
  shift: boolean;
  alt: boolean;
  rawCtrl: boolean;
}

const MODIFIER_ORDER = ["ctrl", "shift", "alt", "rawCtrl"] as const;
const KEY_ALIASES: Record<string, string> = {
  back: "Backspace",
  return: "Enter",
  escape: "Esc",
  space: "Space",
  delete: "Del",
  insert: "Ins",
  pageup: "PgUp",
  pagedown: "PgDn",
  left: "Left",
  right: "Right",
  up: "Up",
  down: "Down",
};
const SPECIAL_KEYS = [
  "Backspace",
  "Tab",
  "Enter",
  "Esc",
  "Space",
  "Del",
  "Ins",
  "Home",
  "End",
  "PgUp",
  "PgDn",
  "Left",
  "Right",
  "Up",
  "Down",
];
const DISPLAY_KEYS: Record<string, string> = {
  Backspace: "Backspace",
  Tab: "Tab",
  Enter: "Enter",
  Esc: "Esc",
  Space: "Space",
  Del: "Del",
  Ins: "Ins",
  Home: "Home",
  End: "End",
  PgUp: "PgUp",
  PgDn: "PgDn",
  Left: "Arrow Left",
  Right: "Arrow Right",
  Up: "Arrow Up",
  Down: "Arrow Down",
};
const SHORT_SPECIAL = new Map(SPECIAL_KEYS.map((key) => [key.toLowerCase(), key]));
/** Browser KeyboardEvent.key names mapped to the canonical KeyChord key names. */
const BROWSER_SPECIAL = new Map([
  ["arrowleft", "Left"],
  ["arrowright", "Right"],
  ["arrowup", "Up"],
  ["arrowdown", "Down"],
  ["escape", "Esc"],
  ["delete", "Del"],
  ["insert", "Ins"],
  ["pageup", "PgUp"],
  ["pagedown", "PgDn"],
]);
const CODE_KEYS: Record<string, string> = {
  Backspace: "Backspace",
  Tab: "Tab",
  Enter: "Enter",
  NumpadEnter: "Enter",
  Escape: "Esc",
  Delete: "Del",
  Insert: "Ins",
  Home: "Home",
  End: "End",
  PageUp: "PgUp",
  PageDown: "PgDn",
  ArrowLeft: "Left",
  ArrowRight: "Right",
  ArrowUp: "Up",
  ArrowDown: "Down",
  Space: "Space",
  NumpadAdd: "+",
  NumpadSubtract: "-",
  NumpadMultiply: "*",
  NumpadDivide: "/",
  NumpadDecimal: ".",
  NumpadEqual: "=",
  Minus: "-",
  Equal: "=",
  BracketLeft: "[",
  BracketRight: "]",
  Semicolon: ";",
  Quote: "'",
  Backquote: "`",
  Backslash: "\\",
  Comma: ",",
  Period: ".",
  Slash: "/",
};

export const isMacPlatform = () => typeof navigator !== "undefined" && /Mac|iPhone|iPad/.test(navigator.userAgent);

const isLetterKey = (key: string) => key.length === 1 && key >= "A" && key <= "Z";
const isDigitKey = (key: string) => key.length === 1 && key >= "0" && key <= "9";
const isPrintableKey = (key: string) => {
  if (key.length !== 1) return false;
  const code = key.charCodeAt(0);
  return code > 32 && code < 127;
};
const isSymbolKey = (key: string) => isPrintableKey(key) && !/[A-Za-z0-9]/.test(key);
const isFunctionKey = (key: string) => /^F([1-9]|1[0-9]|2[0-4])$/.test(key);

function emptyChord(key: string): KeyChord {
  return { key, ctrl: false, shift: false, alt: false, rawCtrl: false };
}

function modifiersText(chord: Pick<KeyChord, "ctrl" | "shift" | "alt" | "rawCtrl">) {
  const modifiers: string[] = [];
  if (chord.ctrl) modifiers.push("Ctrl");
  if (chord.shift) modifiers.push("Shift");
  if (chord.alt) modifiers.push("Alt");
  if (chord.rawCtrl) modifiers.push("RawCtrl");
  return modifiers;
}

/** Canonical KeyChord.to_string(), used for persistence and matching. */
export function formatChord(chord: KeyChord | null): string {
  if (!chord || !chord.key) return "";
  return [...modifiersText(chord), chord.key].join("+");
}

export function chordsEqual(a: KeyChord | null, b: KeyChord | null): boolean {
  if (a === null || b === null) return a === b;
  return a.key === b.key && a.ctrl === b.ctrl && a.shift === b.shift && a.alt === b.alt && a.rawCtrl === b.rawCtrl;
}

function parseKey(text: string): string | null {
  if (text.length === 1) {
    const code = text.charCodeAt(0);
    if (code <= 32 || code >= 127) return null;
    const upper = text.toUpperCase();
    return upper.length === 1 ? upper : text;
  }
  const special = SHORT_SPECIAL.get(text.toLowerCase()) ?? KEY_ALIASES[text.toLowerCase()];
  if (special) return special;
  const functionKey = text.match(/^[fF](\d{1,2})$/);
  if (functionKey) {
    const number = Number(functionKey[1]);
    if (number >= 1 && number <= 24) return `F${number}`;
  }
  return null;
}

function parseModifier(text: string): keyof Pick<KeyChord, "ctrl" | "shift" | "alt" | "rawCtrl"> | null {
  switch (text.toLowerCase()) {
    case "ctrl":
    case "control":
    case "cmd":
    case "command":
      return "ctrl";
    case "shift":
      return "shift";
    case "alt":
    case "option":
      return "alt";
    case "rawctrl":
      return "rawCtrl";
    default:
      return null;
  }
}

/** KeyChord::parse: canonical chord text, including named aliases; null when malformed. */
export function parseChord(text: string): KeyChord | null {
  if (!text) return null;
  let keyStart: number;
  if (text.endsWith("+")) keyStart = text.length - 1;
  else {
    const separator = text.lastIndexOf("+");
    keyStart = separator < 0 ? 0 : separator + 1;
  }
  const key = parseKey(text.slice(keyStart));
  if (!key) return null;
  const chord = emptyChord(key);
  const prefix = keyStart === 0 ? "" : text.slice(0, keyStart - 1);
  if (prefix) {
    for (const part of prefix.split("+")) {
      const modifier = parseModifier(part);
      if (!modifier) return null;
      chord[modifier] = true;
    }
  }
  if (isLetterKey(key) || isDigitKey(key) || !isPrintableKey(key) || !modifiersText(chord).length) return chord;
  return chord.shift ? null : chord;
}

function modifierName(modifier: (typeof MODIFIER_ORDER)[number], mac: boolean) {
  if (modifier === "ctrl") return mac ? "⌘" : "Ctrl";
  if (modifier === "shift") return "Shift";
  if (modifier === "alt") return mac ? "⌥" : "Alt";
  return mac ? "⌃" : "RawCtrl";
}

function keyLabel(key: string) {
  return DISPLAY_KEYS[key] ?? key;
}

/** KeyChord::display_parts, platform-aware: ⌘/⌥/⌃ on macOS, + joined by displayChord. */
export function displayParts(chord: KeyChord | null, mac = false): string[] {
  if (!chord || !chord.key) return [];
  const parts = [];
  for (const modifier of MODIFIER_ORDER) if (chord[modifier]) parts.push(modifierName(modifier, mac));
  parts.push(keyLabel(chord.key));
  return parts;
}

export function displayChord(chord: KeyChord | null, mac = false): string {
  return displayParts(chord, mac).join("+");
}

/** KeyChord::is_menu_accelerator. */
export function isMenuAccelerator(chord: KeyChord | null): boolean {
  if (!chord || !chord.key) return false;
  if (chord.ctrl || chord.alt || chord.rawCtrl) return true;
  return !isPrintableKey(chord.key) && chord.key !== "Space";
}

/** KeyChord::edits_text: a focused text field acts on these chords itself. */
export function editsText(chord: KeyChord | null, mac = false): boolean {
  if (!chord || !chord.key) return false;
  if (!isMenuAccelerator(chord)) return true;
  const mods = { ctrl: chord.ctrl, alt: chord.alt, rawCtrl: chord.rawCtrl };
  const none = !mods.ctrl && !mods.alt && !mods.rawCtrl;
  const ctrlOnly = mods.ctrl && !mods.alt && !mods.rawCtrl;
  const altOnly = mods.alt && !mods.ctrl && !mods.rawCtrl;
  const special = chord.key;
  if (["Left", "Right", "Up", "Down", "Home", "End", "Backspace", "Del"].includes(special)) {
    return none || ctrlOnly || (mac && altOnly);
  }
  if (special === "Ins") return none || ctrlOnly;
  if (["Enter", "Tab", "Esc", "PgUp", "PgDn"].includes(special)) return none;
  if (!isPrintableKey(chord.key)) return false;
  if (mac) {
    if (mods.alt || mods.rawCtrl) return true;
  } else if (mods.ctrl && mods.alt && !mods.rawCtrl) {
    return true;
  }
  return mods.ctrl && !mods.alt && !mods.rawCtrl && ["A", "C", "V", "X", "Y", "Z"].includes(chord.key);
}

/** KeyChord::is_system_shortcut: only the Windows desktop chords whose events reach the app. */
export function isSystemShortcut(chord: KeyChord | null, windows: boolean): boolean {
  if (!chord || !windows) return false;
  return chord.alt && !chord.ctrl && !chord.shift && !chord.rawCtrl && (chord.key === "F4" || chord.key === "Space");
}

function codeKey(code: string): string | null {
  let match = code.match(/^Key([A-Z])$/);
  if (match) return match[1];
  match = code.match(/^Digit([0-9])$/);
  if (match) return match[1];
  match = code.match(/^Numpad([0-9])$/);
  if (match) return match[1];
  return CODE_KEYS[code] ?? null;
}

function eventKey(event: Pick<KeyboardEvent, "key" | "code">): { key: string; dropShift: boolean } | null {
  if (event.code === "NumpadAdd") return { key: "+", dropShift: true };
  if (event.code === "NumpadSubtract") return { key: "-", dropShift: true };
  const key = event.key;
  if (typeof key === "string" && key.length === 1) {
    const code = key.charCodeAt(0);
    if (code > 32 && code < 127) {
      const normalized = /[a-z]/.test(key) ? key.toUpperCase() : key;
      return { key: normalized, dropShift: isSymbolKey(normalized) };
    }
  }
  if (key === " " || key === "Spacebar") return { key: "Space", dropShift: false };
  if (typeof key === "string") {
    const special = SHORT_SPECIAL.get(key.toLowerCase()) ?? BROWSER_SPECIAL.get(key.toLowerCase());
    if (special) return { key: special, dropShift: false };
    if (isFunctionKey(key)) return { key, dropShift: false };
  }
  const fallback = codeKey(event.code);
  if (fallback) return { key: fallback, dropShift: isSymbolKey(fallback) };
  return null;
}

/** KeyChord::from_event for browser KeyboardEvents; null for pure modifiers/unbindable keys. */
export function chordFromEvent(
  event: Pick<KeyboardEvent, "key" | "code" | "ctrlKey" | "metaKey" | "shiftKey" | "altKey">,
  mac = isMacPlatform(),
): KeyChord | null {
  const found = eventKey(event);
  if (!found) return null;
  const chord = emptyChord(found.key);
  if (mac) {
    chord.ctrl = event.metaKey;
    chord.rawCtrl = event.ctrlKey;
  } else {
    chord.ctrl = event.ctrlKey;
    chord.rawCtrl = false;
  }
  chord.shift = event.shiftKey && !found.dropShift;
  chord.alt = event.altKey;
  return chord;
}
