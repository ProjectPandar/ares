import { useId, useState, type ReactNode } from "react";
import { OrcaIcon } from "../shell/icons";
import type { PaintShortcut } from "./paintShortcuts";

/** Bottom action row shared by the four painting panels: help, Erase all left, Done right. */
export function PaintActions({
  children,
  erase,
  eraseDisabled,
  onClose,
  shortcuts,
}: {
  children?: ReactNode;
  erase: () => void;
  eraseDisabled: boolean;
  onClose: () => void;
  shortcuts: readonly PaintShortcut[];
}) {
  const tipId = useId();
  const [open, setOpen] = useState(false);
  return (
    <div className="paint-actions">
      <div className="paint-actions-left">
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
              {shortcuts.length === 0 ? (
                <span className="paint-shortcuts-empty">No shortcuts</span>
              ) : (
                shortcuts.flatMap(([key, meaning]) => [
                  <span key={`${key}-${meaning}-key`} className="paint-shortcut-key">
                    {key}
                  </span>,
                  <span key={`${key}-${meaning}-meaning`} className="paint-shortcut-meaning">
                    {meaning}
                  </span>,
                ])
              )}
            </div>
          )}
        </div>
        {children}
        <button type="button" className="button" disabled={eraseDisabled} onClick={erase}>
          Erase all
        </button>
      </div>
      <button type="button" className="button" onClick={onClose}>
        Done
      </button>
    </div>
  );
}
