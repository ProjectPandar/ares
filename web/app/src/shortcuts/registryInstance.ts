import { saveConfig, storedConfig } from "../state/persistence";
import type { KeyChord } from "./chords";
import { ShortcutRegistry } from "./registry";

/** The browser's single registry instance, loaded from StoredConfig.shortcuts. */
export const shortcutRegistry = new ShortcutRegistry({ overrides: storedConfig.shortcuts });

const listeners = new Set<() => void>();
let version = 0;

export const shortcutVersion = () => version;
export function subscribeShortcuts(listener: () => void) {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

function persist() {
  const saved = shortcutRegistry.save();
  saveConfig({ shortcuts: Object.keys(saved).length ? saved : undefined });
  version++;
  for (const listener of listeners) listener();
}

export function setShortcutBinding(id: string, chord: KeyChord | null): void {
  shortcutRegistry.bind(id, chord);
  persist();
}

export function resetShortcutBinding(id: string): void {
  shortcutRegistry.reset(id);
  persist();
}

export function resetAllShortcutBindings(): void {
  shortcutRegistry.resetAll();
  persist();
}
