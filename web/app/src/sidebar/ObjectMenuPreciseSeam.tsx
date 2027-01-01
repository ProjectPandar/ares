import type { SceneObject } from "@ares-slicer/wasm";
import { type MouseEvent, useState } from "react";
import { PRECISE_SEAM_TYPES, setPartType } from "../state/parts";

/** `MenuFactory::append_menu_item_precise_seam_submenu` (`GUI_Factories.cpp:1458-1584`). */
export function ObjectMenuPreciseSeam({
  targets,
  volumes,
  disabled,
  onClose,
}: {
  targets: readonly { object: number; volume?: number }[];
  volumes: readonly SceneObject["volumes"][number][];
  disabled: boolean;
  onClose: () => void;
}) {
  const [open, setOpen] = useState(false);
  const [position, setPosition] = useState<{ left: number; top: number } | null>(null);
  if (!volumes.length || !volumes.every((item) => item.preciseSeam !== undefined && item.preciseSeam !== null))
    return null;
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
        disabled={disabled}
        title="Choose precise seam subtype"
        onClick={(event) => (event.detail === 0 || position === null ? openSubmenu(event) : setOpen(true))}
        onPointerEnter={(event) => {
          if (event.pointerType === "mouse") openSubmenu(event);
        }}
      >
        <span className="menu-label">Precise Seam Type</span>
        <span className="menu-arrow" aria-hidden>
          ›
        </span>
      </button>
      {open && position && (
        <div
          className="context-menu"
          role="menu"
          aria-label="Precise Seam Type"
          data-submenu="true"
          style={{ position: "fixed", left: position.left, top: position.top, zIndex: 60 }}
        >
          {PRECISE_SEAM_TYPES.map(({ label, type, wire }) => {
            const checked = volumes.some((item) => item.preciseSeam === wire);
            return (
              <button
                key={type}
                type="button"
                role="menuitemcheckbox"
                aria-checked={checked}
                disabled={disabled}
                onClick={() => {
                  setOpen(false);
                  onClose();
                  void setPartType(targets, type);
                }}
              >
                {label}
              </button>
            );
          })}
        </div>
      )}
    </div>
  );
}
