import { useEffect, useRef } from "react";
import { useApp } from "../state/store";
import { MenuRows } from "../shell/MenuRows";
import { instanceMenuRows } from "./instanceMenuRows";

/** `m_instance_menu`: `MenuFactory::append_menu_item_instance_to_object` (`GUI_Factories.cpp:983-1003, 2124`). */
export function InstanceMenu({
  object,
  instances,
  position,
  onClose,
}: {
  object: number;
  instances: readonly number[];
  position: [number, number];
  onClose: () => void;
}) {
  const menu = useRef<HTMLDivElement>(null);
  const scene = useApp((state) => state.scene);
  const selection = useApp((state) => state.filamentSelection);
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
  if (!scene) return null;
  const objectId = scene.objects[object]?.id;
  if (objectId === undefined) return null;
  const rows = instanceMenuRows(
    scene,
    objectId,
    selection.length ? selection : instances.map((instance) => ({ object: objectId, instance })),
  );
  return (
    <div ref={menu} className="object-menu">
      <MenuRows
        rows={rows}
        label="Instance menu"
        onClose={onClose}
        style={{ left: position[0], top: position[1], zIndex: 60 }}
      />
    </div>
  );
}
