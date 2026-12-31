import { useId, useState } from "react";
import { OrcaIcon } from "../shell/icons";

export type CutShortcut = readonly [key: string, meaning: string];

export const CUT_SHORTCUTS: readonly CutShortcut[] = [
  ["Drag", "Move cut line"],
  ["Shift+Drag", "Draw cut line"],
];

export const CONNECTOR_SHORTCUTS: readonly CutShortcut[] = [
  ["Left mouse button", "Add connector"],
  ["Right mouse button", "Remove connector"],
  ["Drag", "Move connector"],
  ["Shift+Left mouse button", "Add connector to selection"],
  ["Alt+Left mouse button", "Remove connector from selection"],
  ["Ctrl+A", "Select all connectors"],
];

export function CutShortcutButton({ shortcuts }: { shortcuts: readonly CutShortcut[] }) {
  const tipId = useId();
  const [open, setOpen] = useState(false);
  return (
    <div className="paint-help">
      <button
        type="button"
        className="paint-help-button"
        aria-label="Shortcuts"
        aria-describedby={open ? tipId : undefined}
        onMouseEnter={() => setOpen(true)}
        onMouseLeave={() => setOpen(false)}
        onFocus={() => setOpen(true)}
        onBlur={() => setOpen(false)}
      >
        <OrcaIcon name="toolbar_tooltip" size={16} />
      </button>
      {open && (
        <div id={tipId} className="paint-shortcuts" role="tooltip">
          {shortcuts.flatMap(([key, meaning]) => [
            <span key={`${key}-${meaning}-key`} className="paint-shortcut-key">
              {key}
            </span>,
            <span key={`${key}-${meaning}-meaning`} className="paint-shortcut-meaning">
              {meaning}
            </span>,
          ])}
        </div>
      )}
    </div>
  );
}
