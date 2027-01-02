import { useRouterState } from "@tanstack/react-router";
import { useRef, useState } from "react";
import { setProjectionView, toggleViewMenu, useViewMenu } from "../viewport/viewMenuState";
import { shortcutAria, shortcutDisplay } from "../shortcuts/labels";
import { useMenuDismiss } from "./useMenuDismiss";

/** BBLTopbar's top menu (`MainFrame.cpp:3622-3641`): Preferences directly in the menu, beside submenus. */
export function MainMenu({ onPreferences }: { onPreferences: () => void }) {
  const [open, setOpen] = useState(false);
  const [viewOpen, setViewOpen] = useState(false);
  const root = useRef<HTMLDivElement>(null);
  const button = useRef<HTMLButtonElement>(null);
  const pathname = useRouterState({ select: (state) => state.location.pathname });
  const perspective = useViewMenu((state) => state.perspective);
  const autoPerspective = useViewMenu((state) => state.autoPerspective);
  const canAuto = pathname === "/prepare" || pathname === "/preview";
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
                  role="menuitemradio"
                  aria-label="Use Perspective View"
                  aria-checked={perspective}
                  onClick={() => {
                    setProjectionView(true);
                    close();
                  }}
                >
                  <span className="menu-label">Use Perspective View</span>
                  <span className="menu-check">{perspective ? "✓" : ""}</span>
                </button>
                <button
                  type="button"
                  role="menuitemradio"
                  aria-label="Use Orthogonal View"
                  aria-checked={!perspective}
                  onClick={() => {
                    setProjectionView(false);
                    close();
                  }}
                >
                  <span className="menu-label">Use Orthogonal View</span>
                  <span className="menu-check">{!perspective ? "✓" : ""}</span>
                </button>
                <button
                  type="button"
                  role="menuitemcheckbox"
                  aria-label="Auto Perspective"
                  aria-checked={autoPerspective}
                  title="Automatically switch between orthographic and perspective when changing from top/bottom/side views."
                  disabled={!canAuto}
                  onClick={() => {
                    toggleViewMenu("autoPerspective");
                    close();
                  }}
                >
                  <span className="menu-label">Auto Perspective</span>
                  <span className="menu-check">{autoPerspective ? "✓" : ""}</span>
                </button>
              </div>
            )}
          </div>
        </div>
      )}
    </div>
  );
}
