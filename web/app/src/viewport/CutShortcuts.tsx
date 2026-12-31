import type { Shortcut } from "./ShortcutHelp";

export const CUT_SHORTCUTS: readonly Shortcut[] = [
  ["Drag", "Move cut line"],
  ["Shift+Drag", "Draw cut line"],
];

export const CONNECTOR_SHORTCUTS: readonly Shortcut[] = [
  ["Left mouse button", "Add connector"],
  ["Right mouse button", "Remove connector"],
  ["Drag", "Move connector"],
  ["Shift+Left mouse button", "Add connector to selection"],
  ["Alt+Left mouse button", "Remove connector from selection"],
  ["Ctrl+A", "Select all connectors"],
];
