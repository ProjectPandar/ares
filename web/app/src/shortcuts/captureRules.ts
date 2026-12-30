import { isMenuAccelerator, isSystemShortcut, type KeyChord } from "./chords";
import type { ShortcutRegistry } from "./registry";

export const GLOBAL_KEY_RULE = "A key that types a character cannot be a global shortcut.";

export function globalKeyAdvice(mac: boolean): string {
  return `Use ${mac ? "⌘" : "Ctrl"} or ${mac ? "⌥" : "Alt"}, or a key that does not type a character.`;
}

/** Why a chord cannot be assigned to `id` in the capture dialog, or null when it can (KBShortcutsDialog.cpp:543-561). */
export function captureRejection(
  registry: ShortcutRegistry,
  id: string,
  chord: KeyChord,
  windows: boolean,
): string | null {
  if (isSystemShortcut(chord, windows)) return "The system uses this shortcut, so it cannot be assigned.";
  const info = registry.info(id);
  if ((info.contexts as readonly string[]).includes("Global") && !isMenuAccelerator(chord)) {
    return `${GLOBAL_KEY_RULE}\n${globalKeyAdvice(registry.platform === "mac")}`;
  }
  const owner = registry.stepOwner(id, chord);
  if (owner) return `Shift and Ctrl with this key belong to ${registry.info(owner).name} and cannot be assigned.`;
  return null;
}
