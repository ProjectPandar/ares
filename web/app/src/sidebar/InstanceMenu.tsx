import { useEffect, useRef, useState } from "react";
import { separateInstances } from "../state/menuCommands";
import { useApp } from "../state/store";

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
  const plater = useApp((state) => state.plater);
  const slicing = useApp((state) => state.slice.status === "slicing");
  const objectId = useApp((state) => state.scene?.objects[object]?.id);
  const copies = useApp((state) => state.scene?.objects[object]?.instances.length ?? 0);
  const [canSplit, setCanSplit] = useState(false);
  useEffect(() => {
    if (!plater || objectId === undefined) return;
    let stale = false;
    void plater.canSetInstanceToObject(object).then((enabled) => !stale && setCanSplit(enabled));
    return () => {
      stale = true;
    };
  }, [plater, object, objectId]);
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
  const all = instances.length === copies;
  return (
    <div
      ref={menu}
      className="context-menu"
      role="menu"
      aria-label="Instance menu"
      style={{ left: position[0], top: position[1] }}
    >
      <button
        type="button"
        role="menuitem"
        disabled={slicing || !canSplit}
        onClick={() => {
          onClose();
          void separateInstances(object, instances);
        }}
      >
        {all ? "Set as Individual Objects" : "Set as An Individual Object"}
      </button>
    </div>
  );
}
