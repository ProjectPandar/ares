import { useRef, useState } from "react";
import { shortcutAria, shortcutDisplay } from "../shortcuts/labels";
import { useMenuDismiss } from "./useMenuDismiss";

/** BBLTopbar's top menu (`MainFrame.cpp:3622-3641`): Preferences directly in the menu, beside future submenus. */
export function MainMenu({ onPreferences }: { onPreferences: () => void }) {
  const [open, setOpen] = useState(false);
  const root = useRef<HTMLDivElement>(null);
  const button = useRef<HTMLButtonElement>(null);
  const close = () => setOpen(false);
  useMenuDismiss(open, root, button, close);
  return (
    <div ref={root} className="file-menu">
      <button
        ref={button}
        className="bar-button"
        aria-haspopup="menu"
        aria-expanded={open}
        onClick={() => setOpen(!open)}
      >
        Menu
      </button>
      {open && (
        <div className="context-menu" role="menu" aria-label="Menu">
          <button
            type="button"
            role="menuitem"
            aria-label="Preferences"
            aria-keyshortcuts={shortcutAria("Preferences")}
            onClick={() => {
              close();
              onPreferences();
            }}
          >
            <span className="menu-label">Preferences</span>
            <span className="menu-shortcut">{shortcutDisplay("Preferences")}</span>
          </button>
        </div>
      )}
    </div>
  );
}
