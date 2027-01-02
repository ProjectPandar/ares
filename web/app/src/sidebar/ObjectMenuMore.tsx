import { type MouseEvent, useRef, useState } from "react";
import { replace3dFile } from "../state/replace3d";

/** The object/part menu's More submenu (`GUI_Factories.cpp:1439-1455`, `:1125-1131`). */
export function ObjectMenuMore({
  object,
  volume,
  disabled,
  onClose,
}: {
  object: number;
  volume: number;
  disabled: boolean;
  onClose: () => void;
}) {
  const input = useRef<HTMLInputElement>(null);
  const [open, setOpen] = useState(false);
  const [position, setPosition] = useState<{ left: number; top: number } | null>(null);
  const openSubmenu = (event: MouseEvent<HTMLButtonElement>) => {
    const rect = event.currentTarget.getBoundingClientRect();
    setPosition({ left: rect.right, top: rect.top });
    setOpen(true);
  };
  return (
    <div className="file-submenu" role="none">
      <button
        type="button"
        role="menuitem"
        aria-haspopup="menu"
        aria-expanded={open}
        onClick={(event) => (event.detail === 0 || position === null ? openSubmenu(event) : setOpen(true))}
        onPointerEnter={(event) => {
          if (event.pointerType === "mouse") openSubmenu(event);
        }}
      >
        <span className="menu-label">More</span>
        <span className="menu-arrow" aria-hidden>
          ›
        </span>
      </button>
      {open && position && (
        <div
          className="context-menu"
          role="menu"
          aria-label="More"
          data-submenu="true"
          style={{ position: "fixed", left: position.left, top: position.top, zIndex: 60 }}
        >
          <button
            type="button"
            role="menuitem"
            title="Replace the selected part with a new 3D file"
            disabled={disabled}
            onClick={() => input.current?.click()}
          >
            Replace 3D file...
          </button>
          <input
            ref={input}
            type="file"
            accept=".stl,.oltp,.obj,.amf,.drc,.3mf,.step,.stp,.scad,.zip"
            hidden
            onChange={(event) => {
              const file = event.target.files?.[0];
              event.target.value = "";
              if (!file) return;
              onClose();
              void replace3dFile(object, volume, file);
            }}
          />
        </div>
      )}
    </div>
  );
}
