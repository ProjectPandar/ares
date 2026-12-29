import { useRef, useState } from "react";
import { orderObjects } from "../state/menuCommands";
import { useApp } from "../state/store";

const ORDERS = [
  { key: "name", label: "Name" },
  { key: "filament", label: "Filament" },
  { key: "height", label: "Height" },
  { key: "size", label: "Size" },
] as const;

/** `MenuFactory::create_plate_menu`'s "Order By" submenu (`GUI_Factories.cpp:2026-2053`). */
export function OrderByMenu({ plate, disabled, onClose }: { plate: number; disabled: boolean; onClose: () => void }) {
  const hasObjects = useApp((state) => (state.scene?.objects.length ?? 0) > 0);
  const plateCount = useApp((state) => state.scene?.plates.length ?? 0);
  const currentPlateEmpty = useApp((state) => (state.scene?.plates[plate]?.instances.length ?? 0) === 0);
  const [submenu, setSubmenu] = useState<{ left: number; top: number } | null>(null);
  const [allSubmenu, setAllSubmenu] = useState<{ left: number; top: number } | null>(null);
  const button = useRef<HTMLButtonElement>(null);
  const allButton = useRef<HTMLButtonElement>(null);
  if (!hasObjects) return null;
  const open = () => {
    const rect = button.current!.getBoundingClientRect();
    setSubmenu({ left: rect.right, top: rect.top });
    setAllSubmenu(null);
  };
  const openAll = () => {
    const rect = allButton.current!.getBoundingClientRect();
    setAllSubmenu({ left: rect.right, top: rect.top });
  };
  const pick = (order: (typeof ORDERS)[number]["key"], allPlates: boolean) => {
    setSubmenu(null);
    setAllSubmenu(null);
    onClose();
    void orderObjects(order, allPlates);
  };
  return (
    <div className="file-submenu" role="none">
      <button
        ref={button}
        type="button"
        role="menuitem"
        aria-haspopup="menu"
        aria-expanded={submenu !== null}
        disabled={disabled}
        title="Order objects by"
        onClick={(event) => (event.detail === 0 || submenu === null ? open() : undefined)}
        onPointerEnter={(event) => {
          if (event.pointerType === "mouse") open();
        }}
      >
        <span className="menu-label">Order By</span>
        <span className="menu-arrow" aria-hidden>
          ›
        </span>
      </button>
      {submenu && (
        <div
          className="context-menu"
          role="menu"
          aria-label="Order By"
          data-submenu="true"
          style={{ position: "fixed", left: submenu.left, top: submenu.top, zIndex: 60 }}
        >
          {ORDERS.map(({ key, label }) => (
            <button
              key={key}
              type="button"
              role="menuitem"
              disabled={disabled || currentPlateEmpty}
              onClick={() => pick(key, false)}
            >
              {label}
            </button>
          ))}
          {plateCount > 1 && (
            <div className="file-submenu" role="none">
              <button
                ref={allButton}
                type="button"
                role="menuitem"
                aria-haspopup="menu"
                aria-expanded={allSubmenu !== null}
                title="Order objects on all plates"
                onClick={(event) => (event.detail === 0 || allSubmenu === null ? openAll() : undefined)}
                onPointerEnter={(event) => {
                  if (event.pointerType === "mouse") openAll();
                }}
              >
                <span className="menu-label">All Plates</span>
                <span className="menu-arrow" aria-hidden>
                  ›
                </span>
              </button>
              {allSubmenu && (
                <div
                  className="context-menu"
                  role="menu"
                  aria-label="All Plates"
                  data-submenu="true"
                  style={{ position: "fixed", left: allSubmenu.left, top: allSubmenu.top, zIndex: 61 }}
                >
                  {ORDERS.map(({ key, label }) => (
                    <button key={key} type="button" role="menuitem" disabled={disabled} onClick={() => pick(key, true)}>
                      {label}
                    </button>
                  ))}
                </div>
              )}
            </div>
          )}
        </div>
      )}
    </div>
  );
}
