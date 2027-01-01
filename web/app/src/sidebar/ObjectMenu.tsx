import { useEffect, useRef } from "react";
import type { FilamentSelection } from "../state/filamentAssignment";
import { useApp } from "../state/store";
import { MenuRows, type MenuRow } from "../shell/MenuRows";
import { objectMenuRows } from "./objectMenuRows";
import { partMenuRows } from "./partMenuRows";
import { selectionMenuRows } from "./selectionMenuRows";
import { chooseReplacementFile } from "./menuRowHelpers";

/** The object/part/selection menu, built as rows in the original's order (`MenuRows`). */
export function ObjectMenu({
  objectId,
  instance,
  volume,
  position,
  onClose,
  onCopies,
  onClone,
}: {
  objectId: number;
  instance?: number;
  volume?: number;
  position: [number, number];
  onClose: () => void;
  onCopies: () => void;
  onClone: (index: number, instance?: number) => void;
}) {
  const menu = useRef<HTMLDivElement>(null);
  const scene = useApp((state) => state.scene);
  const selection = useApp((state) => state.filamentSelection);
  const clipboard = useApp((state) => state.processSettingsClipboard);
  const slicing = useApp((state) => state.slice.status === "slicing");
  const busy = useApp(
    ({ slice, arranging, orienting, loadingFile }) =>
      slice.status === "slicing" || arranging || orienting || loadingFile,
  );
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
  const targets: FilamentSelection[] = selection.some((item) => item.object === objectId && item.volume === volume)
    ? selection
    : [{ object: objectId, volume, instance }];
  const ctx = {
    scene,
    selection: targets,
    clipboard,
    objectId,
    volume,
    instance,
    slicing,
    busy,
    onCopies,
    openReplace: (object: number, target: number) => chooseReplacementFile(object, target, onClose),
  };
  const multi = targets.length > 1;
  const rows: MenuRow[] = multi
    ? selectionMenuRows(ctx)
    : volume !== undefined
      ? partMenuRows(ctx)
      : objectMenuRows(ctx);
  void onClone;
  return (
    <div ref={menu} className="object-menu">
      <MenuRows
        rows={rows}
        label="Object menu"
        onClose={onClose}
        style={{
          left: position[0],
          top: position[1],
          zIndex: 60,
          maxHeight: `calc(100vh - ${position[1] + 8}px)`,
          overflowY: "auto",
        }}
      />
    </div>
  );
}
