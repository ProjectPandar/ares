import { useEffect, useRef } from "react";
import { requestEmbossOpen } from "../state/embossController";
import { addEmbossObjectFromMenu } from "../state/embossText";
import { useApp } from "../state/store";
import { toggleViewMenu, useViewMenu } from "../viewport/viewMenuState";
import { showToolError } from "../state/toolError";
import { AddHandyModelsMenu } from "./AddHandyModelsMenu";
import { AddModelsItem } from "./AddModelsItem";
import { AddPrimitiveMenu } from "./AddPrimitiveMenu";

/** The platform's default menu on a right click on empty space (`MenuFactory::create_default_menu`, `GUI_Factories.cpp:1708-1727`). */
export function DefaultMenu({ position, onClose }: { position: [number, number]; onClose: () => void }) {
  const menu = useRef<HTMLDivElement>(null);
  const slicing = useApp((state) => state.slice.status === "slicing");
  const labels = useViewMenu((state) => state.labels);
  useEffect(() => {
    const close = (event: Event) => {
      if (event instanceof KeyboardEvent ? event.key === "Escape" : !menu.current?.contains(event.target as Node))
        onClose();
    };
    document.addEventListener("pointerdown", close);
    document.addEventListener("keydown", close);
    return () => {
      document.removeEventListener("pointerdown", close);
      document.removeEventListener("keydown", close);
    };
  }, [onClose]);
  return (
    <div
      ref={menu}
      className="context-menu"
      role="menu"
      aria-label="Default menu"
      style={{ left: position[0], top: position[1] }}
    >
      <AddPrimitiveMenu disabled={slicing} onClose={onClose} />
      <AddHandyModelsMenu disabled={slicing} onClose={onClose} />
      <AddModelsItem disabled={slicing} onClose={onClose} />
      <button
        type="button"
        role="menuitem"
        onClick={() => {
          onClose();
          void addEmbossObjectFromMenu()
            .then((target) => {
              if (target) requestEmbossOpen();
            })
            .catch(showToolError);
        }}
      >
        Text
      </button>
      <div role="separator" className="menu-separator" />
      <button
        type="button"
        role="menuitemcheckbox"
        aria-label="Show Labels"
        aria-checked={labels}
        onClick={() => {
          toggleViewMenu("labels");
          onClose();
        }}
      >
        <span className="menu-label">Show Labels</span>
        <span className="menu-check">{labels ? "✓" : ""}</span>
      </button>
    </div>
  );
}
