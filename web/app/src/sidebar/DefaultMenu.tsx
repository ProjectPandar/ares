import { useEffect, useRef } from "react";
import { requestEmbossOpen } from "../state/embossController";
import { addEmbossObjectFromMenu } from "../state/embossText";

/** The 3D view's default context menu (MenuFactory::create_default_menu): "Text" without a selection. */
export function DefaultMenu({ position, onClose }: { position: [number, number]; onClose: () => void }) {
  const menu = useRef<HTMLDivElement>(null);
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
      <button
        type="button"
        role="menuitem"
        onClick={() => {
          onClose();
          void addEmbossObjectFromMenu().then((target) => {
            if (target) requestEmbossOpen();
          });
        }}
      >
        Text
      </button>
    </div>
  );
}
