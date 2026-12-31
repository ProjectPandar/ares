import { useId, useState } from "react";
import { OrcaIcon } from "../shell/icons";
import "./shortcutHelp.css";

export type Shortcut = readonly [key: string, meaning: string];

export function ShortcutHelp({ shortcuts }: { shortcuts: readonly Shortcut[] }) {
  const tipId = useId();
  const [open, setOpen] = useState(false);
  return (
    <div className="shortcut-help">
      <button
        type="button"
        className="shortcut-help-button"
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
        <div id={tipId} className="shortcut-help-tooltip" role="tooltip">
          {shortcuts.length === 0 ? (
            <span className="shortcut-help-empty">No shortcuts</span>
          ) : (
            shortcuts.flatMap(([key, meaning]) => [
              <span key={`${key}-${meaning}-key`} className="shortcut-help-key">
                {key}
              </span>,
              <span key={`${key}-${meaning}-meaning`} className="shortcut-help-meaning">
                {meaning}
              </span>,
            ])
          )}
        </div>
      )}
    </div>
  );
}
