import type { ReactNode } from "react";
import { ShortcutHelp } from "./ShortcutHelp";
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
  return (
    <div className="paint-actions">
      <div className="paint-actions-left">
        <ShortcutHelp shortcuts={shortcuts} />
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
