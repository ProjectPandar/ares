import { formatChord, parseChord, type KeyChord } from "./chords";

/** Chords a browser may keep for itself; used only for the dialog's row note. */
const BROWSER_NOTE_CHORDS = [
  "Ctrl+N",
  "Ctrl+Shift+N",
  "Ctrl+T",
  "Ctrl+Shift+T",
  "Ctrl+W",
  "Ctrl+Shift+W",
  "Ctrl+Tab",
  "Ctrl+Shift+Tab",
  "RawCtrl+Tab",
  "RawCtrl+Shift+Tab",
  "F5",
  "Ctrl+R",
  "Ctrl+Shift+R",
  "Ctrl+0",
  "Ctrl+1",
  "Ctrl+2",
  "Ctrl+3",
  "Ctrl+4",
  "Ctrl+5",
  "Ctrl+6",
  "Ctrl+7",
  "Ctrl+8",
  "Ctrl+9",
  "Ctrl+Shift+I",
  "Ctrl+Shift+J",
  "Ctrl+Shift+C",
  "F11",
  "F12",
  "Alt+F4",
  "Alt+Space",
  "Ctrl+Q",
  "Ctrl+P",
  "Ctrl+S",
  "Ctrl+O",
  "Ctrl+F",
  "Ctrl+D",
  "Ctrl+K",
  "Ctrl+E",
  "Ctrl+J",
  "Ctrl+L",
  "Ctrl+Shift+B",
];
const BROWSER_NOTES = new Set(
  BROWSER_NOTE_CHORDS.map((text) => parseChord(text))
    .filter((chord): chord is KeyChord => chord !== null)
    .map(formatChord),
);

export function browserMayUseChord(chord: KeyChord | null): boolean {
  return !!chord && BROWSER_NOTES.has(formatChord(chord));
}
