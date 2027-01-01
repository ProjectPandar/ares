import { useEffect, useRef } from "react";
import { useApp } from "../state/store";
import { MenuRows, type MenuRow } from "../shell/MenuRows";
import { addHandyModelRows } from "./AddHandyModelsMenu";
import { addModelsRow } from "./AddModelsItem";
import { addPrimitiveRows } from "./AddPrimitiveMenu";

/** The platform's default menu on a right click on empty space (`MenuFactory::create_default_menu`, `GUI_Factories.cpp:1708-1727`). */
export function DefaultMenu({ position, onClose }: { position: [number, number]; onClose: () => void }) {
  const menu = useRef<HTMLDivElement>(null);
  const slicing = useApp((state) => state.slice.status === "slicing");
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
  const rows: MenuRow[] = [
    { label: "Add Primitive", submenu: addPrimitiveRows(), reason: slicing ? "Slicing." : undefined },
    { label: "Add Handy models", submenu: addHandyModelRows(), reason: slicing ? "Slicing." : undefined },
    { ...addModelsRow(), reason: slicing ? "Slicing." : undefined },
  ];
  return (
    <div ref={menu}>
      <MenuRows
        rows={rows}
        label="Default menu"
        onClose={onClose}
        style={{ left: position[0], top: position[1], zIndex: 60 }}
      />
    </div>
  );
}
