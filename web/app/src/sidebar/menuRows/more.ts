import type { MenuRow } from "../../shell/MenuRows";
import { exportStl, stlSelectionKind } from "../../state/exports";
import { replace3dFile, replaceAll3dFiles } from "../../state/replace3d";
import { chooseFiles } from "../filePicker";
import { selectedObject, targetVolume } from "./context";
import { targetsOf, type MenuContext } from "./context";

export function moreRows(ctx: MenuContext): MenuRow[] {
  const rows: MenuRow[] = [];
  const targets = targetsOf(ctx);
  const item = ctx.scene.objects[ctx.objectIndex]!;
  const replaceVolume =
    targets.length === 1
      ? ctx.volume !== undefined
        ? item.volumes.findIndex(({ id }) => id === ctx.volume)
        : item.volumes.length === 1
          ? 0
          : -1
      : -1;
  if (replaceVolume >= 0 && ctx.openReplace) {
    rows.push({
      label: "Replace 3D file...",
      title: "Replace the selected part with a new 3D file",
      disabled: ctx.busy,
      run: () => ctx.openReplace?.(ctx.objectIndex, replaceVolume),
    });
  }
  const selectedVolumes = targets.flatMap((target) => {
    const object = selectedObject(ctx.scene, target.object);
    if (!object) return [];
    if (target.volume === undefined) return object.volumes.map((volume) => ({ object, volume }));
    const volume = targetVolume(object, target.volume);
    return volume ? [{ object, volume }] : [];
  });
  const selectedCut = targets.some((target) => selectedObject(ctx.scene, target.object)?.isCut === true);
  const canReplaceAll = !selectedCut && selectedVolumes.length !== 1;
  rows.push({
    label: "Replace all with 3D files...",
    title: "Replace all selected parts with 3D files from folder",
    disabled: ctx.busy || !canReplaceAll,
    run: () =>
      chooseFiles(".stl,.oltp,.obj,.amf,.drc,.3mf,.step,.stp,.scad,.zip", true, (files) => {
        ctx.onClose();
        void replaceAll3dFiles(targets, files);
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
    }
  }
  return rows;
}

export function chooseReplacementFile(object: number, volume: number, onClose: () => void) {
  chooseFiles(".stl,.oltp,.obj,.amf,.drc,.3mf,.step,.stp,.scad,.zip", false, ([file]) => {
    if (!file) return;
    onClose();
    void replace3dFile(object, volume, file);
  });
}
