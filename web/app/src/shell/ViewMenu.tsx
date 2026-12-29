import { useRef, useState } from "react";
import { ctrlLabel, mac } from "./keys";
import { useMenuDismiss } from "./useMenuDismiss";

/** The top menu's View drop-down, with the Preferences item MainFrame appends (MainFrame.cpp:3634). */
export function ViewMenu({ onPreferences }: { onPreferences: () => void }) {
  const [open, setOpen] = useState(false);
  const root = useRef<HTMLDivElement>(null);
  const button = useRef<HTMLButtonElement>(null);
  const close = () => setOpen(false);
  useMenuDismiss(open, root, button, close);
  const shortcut = mac ? `${ctrlLabel},` : `${ctrlLabel}P`;
  return (
    <div ref={root} className="file-menu">
      <button
        ref={button}
        className="bar-button"
        aria-haspopup="menu"
        aria-expanded={open}
        onClick={() => setOpen(!open)}
      >
        View
      </button>
      {open && (
        <div className="context-menu" role="menu" aria-label="View">
          <button
            type="button"
            role="menuitem"
            aria-label="Preferences"
            aria-keyshortcuts={mac ? "Meta+," : "Control+P"}
            onClick={() => {
              close();
              onPreferences();
            }}
          >
            <span className="menu-label">Preferences</span>
            <span className="menu-shortcut">{shortcut}</span>
          </button>
        </div>
      )}
    </div>
  );
}
