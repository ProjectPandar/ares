import { useRef, useState } from "react";
import { setProjectionView, useViewMenu } from "../viewport/viewMenuState";
import { useMenuDismiss } from "./useMenuDismiss";

/** MainFrame's View menu perspective rows (`MainFrame.cpp:3447-3465`). */
export function ViewMenu() {
  const [open, setOpen] = useState(false);
  const root = useRef<HTMLDivElement>(null);
  const button = useRef<HTMLButtonElement>(null);
  const perspective = useViewMenu((state) => state.perspective);
  const close = () => setOpen(false);
  useMenuDismiss(open, root, button, close);
  const pick = (value: boolean) => {
    setProjectionView(value);
    close();
  };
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
          <button type="button" role="menuitemradio" aria-checked={perspective} onClick={() => pick(true)}>
            Use Perspective View
          </button>
          <button type="button" role="menuitemradio" aria-checked={!perspective} onClick={() => pick(false)}>
            Use Orthogonal View
          </button>
        </div>
      )}
    </div>
  );
}
