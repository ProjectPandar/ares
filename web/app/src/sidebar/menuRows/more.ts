import type { MenuRow } from "../../shell/MenuRows";
import { exportStl, stlSelectionKind } from "../../state/exports";
import { replace3dFile } from "../../state/replace3d";
import { chooseFiles } from "../filePicker";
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
