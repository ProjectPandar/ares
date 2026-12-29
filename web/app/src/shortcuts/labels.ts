import type { KeyChord } from "./chords";
import { shortcutRegistry } from "./registryInstance";

/** Menu/tooltip label from the registry; updates after an edit because menus render when opened. */
export const shortcutDisplay = (id: string) => shortcutRegistry.display(id);

export function withShortcut(text: string, id: string): string {
  return shortcutRegistry.withKey(text, id);
}

const ARIA_KEYS: Record<string, string> = {
  Esc: "Escape",
  Del: "Delete",
  Ins: "Insert",
  PgUp: "PageUp",
  PgDn: "PageDown",
  Left: "ArrowLeft",
  Right: "ArrowRight",
  Up: "ArrowUp",
  Down: "ArrowDown",
};

/** `aria-keyshortcuts` text for a registry binding, e.g. Control+O / Meta+, on macOS. */
export function shortcutAria(id: string): string | undefined {
  const chord: KeyChord | null = shortcutRegistry.binding(id);
  if (!chord) return undefined;
  const parts: string[] = [];
  if (chord.ctrl) parts.push(shortcutRegistry.platform === "mac" ? "Meta" : "Control");
  if (chord.shift) parts.push("Shift");
  if (chord.alt) parts.push("Alt");
  if (chord.rawCtrl) parts.push("Control");
  parts.push(ARIA_KEYS[chord.key] ?? chord.key);
  return parts.join("+");
}
