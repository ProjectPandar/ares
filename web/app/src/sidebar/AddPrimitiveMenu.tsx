import type { PrimitiveShape } from "@ares-slicer/wasm";
import { useRef, useState } from "react";
import { addPrimitive, PRIMITIVE_SHAPES } from "../state/primitiveSize";
import { addSvgObject } from "../state/svgText";
import { requestSvgOpen } from "../state/svgController";
import { showToolError } from "../state/toolError";

/** `MenuFactory::append_submenu_add_generic` (`GUI_Factories.cpp:610-638`) primitive submenu. */
export function AddPrimitiveMenu({ disabled, onClose }: { disabled?: boolean; onClose: () => void }) {
  const [submenu, setSubmenu] = useState<{ left: number; top: number } | null>(null);
  const button = useRef<HTMLButtonElement>(null);
  const svgInput = useRef<HTMLInputElement>(null);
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
        title="Add a primitive shape"
        onClick={(event) => (event.detail === 0 || submenu === null ? open() : undefined)}
        onPointerEnter={(event) => {
          if (event.pointerType === "mouse") open();
        }}
      >
        <span className="menu-label">Add Primitive</span>
        <span className="menu-arrow" aria-hidden>
          ›
        </span>
      </button>
      {submenu && (
        <div
          className="context-menu"
          role="menu"
          aria-label="Add Primitive"
          data-submenu="true"
          style={{ position: "fixed", left: submenu.left, top: submenu.top, zIndex: 60 }}
        >
          <button
            type="button"
            role="menuitem"
            disabled={disabled}
            onClick={() => {
              setSubmenu(null);
              svgInput.current?.click();
            }}
          >
            SVG
          </button>
          {PRIMITIVE_SHAPES.map((shape: PrimitiveShape) => (
            <button
              key={shape}
              type="button"
              role="menuitem"
              disabled={disabled}
              onClick={() => {
                setSubmenu(null);
                onClose();
                void addPrimitive(shape);
              }}
            >
              {shape}
            </button>
          ))}
        </div>
      )}
      <input
        ref={svgInput}
        type="file"
        accept=".svg"
        hidden
        onChange={(event) => {
          const file = event.target.files?.[0];
          event.target.value = "";
          if (!file) return;
          onClose();
          void addSvgObject(file)
            .then((target) => {
              if (target) requestSvgOpen();
            })
            .catch(showToolError);
        }}
      />
    </div>
  );
}
