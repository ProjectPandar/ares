import { formatChord, isMenuAccelerator, parseChord } from "./chords";
import { SHORTCUT_TABLE } from "./shortcutTable";

const isRecord = (value: unknown): value is Record<string, unknown> =>
  typeof value === "object" && value !== null && !Array.isArray(value);
const ENTRIES_BY_KEY = new Map<string, (typeof SHORTCUT_TABLE)[number]>(
  SHORTCUT_TABLE.map((entry) => [entry.configKey, entry]),
);

/**
 * Validates each stored shortcut override on its own (Shortcuts.cpp:373-391).
 * Unknown keys and invalid chords are dropped without invalidating the rest of `ares.config`;
 * `"none"` means explicitly unbound; a Global row keeps only a menu accelerator.
 */
export function cleanShortcutOverrides(value: unknown): Record<string, string> {
  if (!isRecord(value)) return {};
  const clean: Record<string, string> = {};
  for (const [key, raw] of Object.entries(value)) {
    const entry = ENTRIES_BY_KEY.get(key);
    if (!entry || typeof raw !== "string") continue;
    if (raw === "none") {
      clean[key] = "none";
      continue;
    }
    const chord = parseChord(raw);
    if (!chord) continue;
    if ((entry.contexts as readonly string[]).includes("Global") && !isMenuAccelerator(chord)) continue;
    clean[key] = formatChord(chord);
  }
  return clean;
}
