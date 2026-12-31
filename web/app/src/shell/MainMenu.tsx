import { useRouterState } from "@tanstack/react-router";
import { useRef, useState } from "react";
import { shortcutAria, shortcutDisplay } from "../shortcuts/labels";
import { useApp } from "../state/store";
import { setShowImexToolheadBoxes } from "../state/viewMenuPersistence";
import { useMenuDismiss } from "./useMenuDismiss";

/** BBLTopbar's top menu (`MainFrame.cpp:3622-3641`): Preferences directly in the menu, beside future submenus. */
export function MainMenu({ onPreferences }: { onPreferences: () => void }) {
  const [open, setOpen] = useState(false);
  const [viewOpen, setViewOpen] = useState(false);
  const root = useRef<HTMLDivElement>(null);
  const button = useRef<HTMLButtonElement>(null);
  const pathname = useRouterState({ select: (state) => state.location.pathname });
  const isImex = useApp((state) => state.plateImex?.isImex === true);
  const showBoxes = useApp((state) => state.showImexToolheadBoxes);
  const showView = pathname === "/preview" && isImex;
  const close = () => {
    setOpen(false);
    setViewOpen(false);
  };
  useMenuDismiss(open, root, button, close);
  return (
    <div ref={root} className="file-menu">
      <button
        ref={button}
        className="bar-button"
        aria-haspopup="menu"
        aria-expanded={open}
        onClick={() => {
          setOpen(!open);
          setViewOpen(false);
        }}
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
          {showView && (
            <div role="none">
              <button
                type="button"
                role="menuitem"
                aria-label="View"
                aria-haspopup="menu"
                aria-expanded={viewOpen}
                onClick={() => setViewOpen(!viewOpen)}
              >
                <span className="menu-label">View</span>
              </button>
              {viewOpen && (
                <div className="context-menu" role="menu" aria-label="View">
                  <button
                    type="button"
                    role="menuitemcheckbox"
                    aria-label="Show IDEX/IQEX Toolhead Boxes"
                    aria-checked={showBoxes}
                    title="Show the IDEX/IQEX toolhead representation around each active nozzle in the G-code preview."
                    onClick={() => {
                      setShowImexToolheadBoxes(!showBoxes);
                      close();
                    }}
                  >
                    <span className="menu-label">Show IDEX/IQEX Toolhead</span>
                    <span className="menu-check">{showBoxes ? "✓" : ""}</span>
                  </button>
                </div>
              )}
            </div>
          )}
        </div>
      )}
    </div>
  );
}
