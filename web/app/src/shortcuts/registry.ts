import {
  chordsEqual,
  displayChord,
  formatChord,
  isMacPlatform,
  isMenuAccelerator,
  parseChord,
  type KeyChord,
  type Platform,
} from "./chords";
import { cleanShortcutOverrides } from "./overrides";
import { SHORTCUT_TABLE } from "./shortcutTable";

export const CONTEXT_BITS = {
  Global: 1,
  Plater: 2,
  Preview: 4,
  ObjectList: 8,
  Painting: 16,
} as const;
export type ShortcutContext = keyof typeof CONTEXT_BITS;
export type ShortcutId = (typeof SHORTCUT_TABLE)[number]["id"];
export type ShortcutEntry = (typeof SHORTCUT_TABLE)[number];

export const STEP_SHIFT = 1;
export const STEP_CTRL = 2;

export interface ShortcutMatch {
  id: ShortcutId;
  stepModifiers: number;
}

export type ShortcutOverrides = Partial<Record<string, string>>;

const ENTRIES_BY_ID = new Map<string, ShortcutEntry>(SHORTCUT_TABLE.map((entry) => [entry.id, entry]));

function contextMask(contexts: readonly string[]) {
  let mask = 0;
  for (const context of contexts) mask |= CONTEXT_BITS[context as ShortcutContext] ?? 0;
  return mask;
}

function sharesContext(a: number, b: number) {
  return (a & b) !== 0 || (a & CONTEXT_BITS.Global) !== 0 || (b & CONTEXT_BITS.Global) !== 0;
}

function stepModifiers(chord: KeyChord, binding: KeyChord | null) {
  if (!binding || binding.shift || binding.ctrl) return 0;
  if (chord.key !== binding.key || chord.alt !== binding.alt || chord.rawCtrl !== binding.rawCtrl) return 0;
  let steps = 0;
  if (chord.shift) steps |= STEP_SHIFT;
  if (chord.ctrl) steps |= STEP_CTRL;
  return steps;
}

/**
 * ShortcutRegistry (`Shortcuts.cpp:279-410`): defaults for all 98 metadata rows overlaid with
 * user overrides, with the chord index every dispatcher looks up.
 */
export class ShortcutRegistry {
  readonly #platform: Platform;
  readonly #mac: boolean;
  readonly #overrides = new Map<string, KeyChord | null>();
  readonly #index = new Map<string, string[]>();

  constructor(options: { platform?: Platform; overrides?: unknown } = {}) {
    this.#platform = options.platform ?? (isMacPlatform() ? "mac" : "other");
    this.#mac = this.#platform === "mac";
    if (options.overrides !== undefined) this.load(options.overrides);
    else this.#rebuild();
  }

  get platform() {
    return this.#platform;
  }

  info(id: string): ShortcutEntry {
    const entry = ENTRIES_BY_ID.get(id);
    if (!entry) throw new Error(`Unknown shortcut ${id}`);
    return entry;
  }

  defaultChord(id: string): KeyChord | null {
    const entry = this.info(id);
    return parseChord(this.#mac ? entry.defaultMacChord : entry.defaultChord);
  }

  binding(id: string): KeyChord | null {
    if (this.#overrides.has(id)) return this.#overrides.get(id) ?? null;
    return this.defaultChord(id);
  }

  isCustomized(id: string): boolean {
    return this.#overrides.has(id);
  }

  display(id: string): string {
    return displayChord(this.binding(id), this.#mac);
  }

  withKey(text: string, id: string): string {
    const key = this.display(id);
    return key ? `${text} [${key}]` : text;
  }

  accelerator(id: string): string {
    const chord = this.binding(id);
    return chord && isMenuAccelerator(chord) ? formatChord(chord) : "";
  }

  lookup(context: ShortcutContext, chord: KeyChord | null): ShortcutId | null {
    if (!chord || !chord.key) return null;
    const ids = this.#index.get(formatChord(chord));
    if (!ids) return null;
    const bit = CONTEXT_BITS[context];
    for (const id of ids) {
      if (contextMask(this.info(id).contexts) & bit) return id as ShortcutId;
    }
    return null;
  }

  match(context: ShortcutContext, chord: KeyChord | null): ShortcutMatch | null {
    const exact = this.lookup(context, chord);
    if (exact) return { id: exact, stepModifiers: 0 };
    if (!chord || (!chord.shift && !chord.ctrl)) return null;
    const bit = CONTEXT_BITS[context];
    for (const entry of SHORTCUT_TABLE) {
      if (!entry.modifierVariants || !(contextMask(entry.contexts) & bit)) continue;
      const steps = stepModifiers(chord, this.binding(entry.id));
      if (steps) return { id: entry.id, stepModifiers: steps };
    }
    return null;
  }

  conflicts(id: string, chord: KeyChord | null): ShortcutId[] {
    if (!chord || !chord.key) return [];
    const entry = this.info(id);
    const mask = contextMask(entry.contexts);
    const out: ShortcutId[] = [];
    for (const other of SHORTCUT_TABLE) {
      if (other.id === id || !sharesContext(mask, contextMask(other.contexts))) continue;
      if (chordsEqual(this.binding(other.id), chord)) out.push(other.id);
    }
    return out;
  }

  stepOwner(id: string, chord: KeyChord | null): ShortcutId | null {
    if (!chord) return null;
    const mask = contextMask(this.info(id).contexts);
    for (const other of SHORTCUT_TABLE) {
      if (other.modifierVariants && other.id !== id && sharesContext(mask, contextMask(other.contexts))) {
        const steps = stepModifiers(chord, this.binding(other.id));
        if (steps === STEP_SHIFT || steps === STEP_CTRL) return other.id;
      }
    }
    return null;
  }

  bind(id: string, chord: KeyChord | null): void {
    const normalized = chord && chord.key ? chord : null;
    if (chordsEqual(normalized, this.defaultChord(id))) this.#overrides.delete(id);
    else this.#overrides.set(id, normalized);
    this.#rebuild();
  }

  reset(id: string): void {
    this.#overrides.delete(id);
    this.#rebuild();
  }

  resetAll(): void {
    this.#overrides.clear();
    this.#rebuild();
  }

  load(overrides: unknown): void {
    this.#overrides.clear();
    if (overrides && typeof overrides === "object" && !Array.isArray(overrides)) {
      const clean = cleanShortcutOverrides(overrides);
      for (const entry of SHORTCUT_TABLE) {
        const raw = clean[entry.configKey];
        if (raw === undefined) continue;
        this.#overrides.set(entry.id, raw === "none" ? null : parseChord(raw));
      }
    }
    this.#rebuild();
  }

  save(): ShortcutOverrides {
    const out: Record<string, string> = {};
    for (const entry of SHORTCUT_TABLE) {
      if (!this.#overrides.has(entry.id)) continue;
      const chord = this.#overrides.get(entry.id) ?? null;
      out[entry.configKey] = chord ? formatChord(chord) : "none";
    }
    return out;
  }

  #rebuild(): void {
    this.#index.clear();
    for (const entry of SHORTCUT_TABLE) {
      const chord = this.binding(entry.id);
      if (!chord || !chord.key) continue;
      const key = formatChord(chord);
      const ids = this.#index.get(key);
      if (ids) ids.push(entry.id);
      else this.#index.set(key, [entry.id]);
    }
  }
}
