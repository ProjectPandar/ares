import type { FilamentSelection } from "../state/filamentAssignment";
import { useApp } from "../state/store";
import { PopupMenu } from "../shell/PopupMenu";
import type { MenuRow } from "../shell/MenuRows";
import { objectMenuRows } from "./objectMenuRows";
import { partMenuRows } from "./partMenuRows";
import { selectionMenuRows } from "./selectionMenuRows";
import { chooseReplacementFile } from "./menuRowHelpers";
import { useObjectMenuState } from "./objectMenuState";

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
  const scene = useApp((state) => state.scene);
  const selection = useApp((state) => state.filamentSelection);
  const clipboard = useApp((state) => state.processSettingsClipboard);
  const slicing = useApp((state) => state.slice.status === "slicing");
  const busy = useApp(
    ({ slice, arranging, orienting, loadingFile }) =>
      slice.status === "slicing" || arranging || orienting || loadingFile,
  );
  const data = useObjectMenuState(scene, selection, objectId, instance, volume);
  if (!scene) return null;
  const targets: FilamentSelection[] = data.targets;
  const ctx = {
    scene,
    selection: targets,
    clipboard,
    objectId,
    volume,
    instance,
    slicing,
    busy,
    objectIndex: data.objectIndex,
    onClose,
    onClone,
    onCopies,
    openReplace: (object: number, target: number) => chooseReplacementFile(object, target, onClose),
    flush: data.flush,
    drop: data.drop,
  };
  const multi = targets.length > 1;
  const rows: MenuRow[] = multi
    ? selectionMenuRows(ctx)
    : volume !== undefined
      ? partMenuRows(ctx)
      : objectMenuRows(ctx);
  return (
    <PopupMenu
      rows={rows}
      label="Object menu"
      position={position}
      onClose={onClose}
      className="object-menu"
      ariaBusy={data.flushPending}
      style={{ maxHeight: `calc(100vh - ${position[1] + 8}px)`, overflowY: "auto" }}
    />
  );
}
