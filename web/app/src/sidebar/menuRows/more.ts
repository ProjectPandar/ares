import type { MenuRow } from "../../shell/MenuRows";
import { exportDrc, exportStl, stlSelectionKind } from "../../state/exports";
import { replace3dFile, replaceAll3dFiles } from "../../state/replace3d";
import { chooseFiles, MODEL_FILE_ACCEPT } from "../filePicker";
import { selectedObject } from "./context";
import { targetsOf, type MenuContext } from "./context";

export function moreRows(ctx: MenuContext): MenuRow[] {
  const rows: MenuRow[] = [];
  const targets = targetsOf(ctx);
  const parts: { object: number; volume: number }[] = [];
  let selectedCount = 0;
  for (const target of targets) {
    const objectIndex = ctx.scene.objects.findIndex(({ id }) => id === target.object);
    if (objectIndex < 0) continue;
    const object = ctx.scene.objects[objectIndex]!;
    if (target.volume !== undefined) {
      const volume = object.volumes.findIndex(({ id }) => id === target.volume);
      if (volume >= 0) {
        parts.push({ object: objectIndex, volume });
        selectedCount += 1;
      }
      continue;
    }
    const copies = target.instance === undefined ? object.instances.length : 1;
    selectedCount += copies * object.volumes.length;
    for (let volume = 0; volume < object.volumes.length; volume += 1) parts.push({ object: objectIndex, volume });
  }
  const selectedCut = targets.some((target) => selectedObject(ctx.scene, target.object)?.isCut === true);
  const canReplaceOne = !selectedCut && selectedCount === 1;
  if (targets.length === 1 && ctx.openReplace) {
    const replaceVolume = parts[0]?.volume ?? -1;
    rows.push({
      label: "Replace 3D file...",
      title: "Replace the selected part with a new 3D file",
      disabled: ctx.busy || !canReplaceOne,
      run: () => ctx.openReplace?.(parts[0]?.object ?? ctx.objectIndex, replaceVolume),
    });
  }
  const canReplaceAll = !selectedCut && selectedCount !== 1;
  rows.push({
    label: "Replace all with 3D files...",
    title: "Replace all selected parts with 3D files from folder",
    disabled: ctx.busy || !canReplaceAll,
    run: () =>
      chooseFiles(MODEL_FILE_ACCEPT, true, (files) => {
        ctx.onClose();
        void replaceAll3dFiles(parts, files);
      }),
  });
  if (ctx.volume === undefined) {
    const kind = stlSelectionKind(ctx.scene, targets);
    if (targets.length <= 1) {
      rows.push({
        label: "Export as one STL...",
        title: "Export as one STL",
        disabled: ctx.busy || kind !== "single",
        run: () => void exportStl(targets, false),
      });
      rows.push({
        label: "Export as one DRC...",
        title: "Export as one DRC",
        disabled: ctx.busy || kind !== "single",
        run: () => void exportDrc(targets, false),
      });
    } else if (targets.every((t) => t.volume === undefined)) {
      rows.push({
        label: "Export as one STL...",
        title: "Export as one STL",
        disabled: ctx.busy || kind !== "multiple",
        run: () => void exportStl(targets, false),
      });
      rows.push({
        label: "Export as STLs...",
        title: "Export as STLs",
        disabled: ctx.busy || kind !== "multiple",
        run: () => void exportStl(targets, true),
      });
      rows.push({
        label: "Export as one DRC...",
        title: "Export as one DRC",
        disabled: ctx.busy || kind !== "multiple",
        run: () => void exportDrc(targets, false),
      });
      rows.push({
        label: "Export as DRCs...",
        title: "Export as DRCs",
        disabled: ctx.busy || kind !== "multiple",
        run: () => void exportDrc(targets, true),
      });
    }
  }
  return rows;
}

export function chooseReplacementFile(object: number, volume: number, onClose: () => void) {
  chooseFiles(MODEL_FILE_ACCEPT, false, ([file]) => {
    if (!file) return;
    onClose();
    void replace3dFile(object, volume, file);
  });
}
