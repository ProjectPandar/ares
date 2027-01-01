import { useEffect, useState } from "react";
import type { FilamentSelection } from "../state/filamentAssignment";
import { useApp } from "../state/store";
import { PopupMenu } from "../shell/PopupMenu";
import type { MenuRow } from "../shell/MenuRows";
import { objectMenuRows } from "./objectMenuRows";
import { partMenuRows } from "./partMenuRows";
import { selectionMenuRows } from "./selectionMenuRows";
import { chooseReplacementFile } from "./menuRows/more";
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
  const liveBusy = useApp(
    ({ slice, arranging, orienting, loadingFile }) =>
      slice.status === "slicing" || arranging || orienting || loadingFile,
  );
  // A native menu is built once when it opens; keep the busy state from that moment.
  const [busy] = useState(liveBusy);
  const data = useObjectMenuState(scene, selection, objectId, instance, volume);
  const plater = useApp((state) => state.plater);
  const editVolume =
    volume ??
    (data.objectIndex >= 0 && scene?.objects[data.objectIndex]?.volumes.length === 1
      ? scene.objects[data.objectIndex]!.volumes[0]!.id
      : undefined);
  const [editKind, setEditKind] = useState<{ key: string; text: boolean; svg: boolean } | null>(null);
  const editKey = `${data.objectIndex}:${editVolume}`;
  useEffect(() => {
    if (editVolume === undefined || data.objectIndex < 0 || !plater || !scene?.objects[data.objectIndex]) return;
    const volumeIndex = scene.objects[data.objectIndex]!.volumes.findIndex(({ id }) => id === editVolume);
    if (volumeIndex < 0) return;
    let stale = false;
    void Promise.all([
      plater.textVolumeSettings(data.objectIndex, volumeIndex).then((value) => value !== null),
      plater.svgVolumeSettings(data.objectIndex, volumeIndex).then((value) => value !== null),
    ]).then(([text, svg]) => {
      if (!stale) setEditKind({ key: editKey, text, svg });
    });
    return () => {
      stale = true;
    };
  }, [plater, scene, data.objectIndex, editVolume, editKey]);
  if (!scene) return null;
  const targets: FilamentSelection[] = data.targets;
  const ctx = {
    scene,
    selection: targets,
    clipboard,
    objectId,
    volume,
    instance,
    busy,
    objectIndex: data.objectIndex,
    onClose,
    onClone,
    onCopies,
    openReplace: (object: number, target: number) => chooseReplacementFile(object, target, onClose),
    flush: data.flush,
    drop: data.drop,
    editText: editKind?.key === editKey && editKind.text,
    editSvg: editKind?.key === editKey && editKind.svg,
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
    />
  );
}
