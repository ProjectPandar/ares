import { useRef, useState } from "react";
import { HANDY_MODELS, loadHandyModel } from "../state/handyModels";

/** `MenuFactory::append_submenu_add_handy_model` (`GUI_Factories.cpp:714-724`). */
export function AddHandyModelsMenu({ disabled, onClose }: { disabled?: boolean; onClose: () => void }) {
  const [submenu, setSubmenu] = useState<{ left: number; top: number } | null>(null);
  const button = useRef<HTMLButtonElement>(null);
  const open = () => {
    const rect = button.current!.getBoundingClientRect();
    setSubmenu({ left: rect.right, top: rect.top });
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
        title="Add a bundled handy model"
        onClick={(event) => (event.detail === 0 || submenu === null ? open() : undefined)}
        onPointerEnter={(event) => {
          if (event.pointerType === "mouse") open();
        }}
      >
        <span className="menu-label">Add Handy models</span>
        <span className="menu-arrow" aria-hidden>
          ›
        </span>
      </button>
      {submenu && (
        <div
          className="context-menu"
          role="menu"
          aria-label="Add Handy models"
          data-submenu="true"
          style={{ position: "fixed", left: submenu.left, top: submenu.top, zIndex: 60 }}
        >
          {HANDY_MODELS.map((model, index) => (
            <button
              key={model.key}
              type="button"
              role="menuitem"
              disabled={disabled}
              onClick={() => {
                setSubmenu(null);
                onClose();
                void loadHandyModel(index);
              }}
            >
              {model.label}
            </button>
          ))}
        </div>
      )}
    </div>
  );
}
