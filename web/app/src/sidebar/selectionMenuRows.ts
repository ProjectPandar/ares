import type { MenuRow } from "../shell/MenuRows";
import {
  alignDistributeRows,
  changeTypeRows,
  filamentRows,
  modifyRows,
  moreRows,
  preciseSeamRows,
  processRows,
  transformRows,
  type MenuContext,
} from "./menuRowHelpers";
import { centerObjects, dropObjects } from "../state/plates";
import { assembleAvailability, assembleSelection } from "../state/assemble";
import { deleteSelection } from "../state/clipboard";
import { setAutoDrop, setPrintable } from "../state/printable";
import { fixModel } from "../state/fixModel";

export function selectionMenuRows(ctx: MenuContext): MenuRow[] {
  const objects = [
    ...new Set(
      ctx.selection.map((t) => ctx.scene.objects.findIndex(({ id }) => id === t.object)).filter((i) => i >= 0),
    ),
  ];
  const parts = ctx.selection.length > 0 && ctx.selection.every((t) => t.volume !== undefined);
  const keys = ctx.selection.map(
    (t) => [ctx.scene.objects.findIndex(({ id }) => id === t.object), t.instance ?? 0] as const,
  );
  const allPrint = objects.every((i) => ctx.scene.objects[i]?.instances.every((inst) => inst.printable));
  const allDrop = objects.every((i) => ctx.scene.objects[i]?.instances[0]?.auto_drop !== false);
  if (parts) {
    const seam = preciseSeamRows(ctx);
    return [
      { label: "Center", run: () => void centerObjects(objects) },
      { label: "Drop", run: () => void dropObjects(keys.map(([o, i]) => [o, i] as [number, number])) },
      { label: "Transform", submenu: transformRows(ctx, false, true) },
      { label: "Align/Distribute", submenu: alignDistributeRows(ctx) },
      { label: "Modify", submenu: modifyRows(ctx, false) },
      "-",
      { label: "Delete", shortcut: "DeleteSelected", run: () => void deleteSelection("list") },
      "-",
      ...filamentRows(ctx),
      { label: "Change Type", submenu: changeTypeRows(ctx) },
      ...(seam.length ? [{ label: "Precise Seam Type", submenu: seam }] : []),
      { label: "Auto Drop", checked: allDrop, run: () => void setAutoDrop(objects, !allDrop) },
      "-",
      ...processRows(ctx),
      "-",
      { label: "More", submenu: [] },
    ];
  }
  const assemble = assembleAvailability(ctx.scene, [...ctx.selection]);
  return [
    ...(assemble ? [{ label: "Assemble", run: () => void assembleSelection() }] : []),
    ...(assemble ? ["-" as const] : []),
    { label: "Center", run: () => void centerObjects(objects) },
    { label: "Drop", run: () => void dropObjects(keys.map(([o, i]) => [o, i] as [number, number])) },
    { label: "Transform", submenu: transformRows(ctx, false, true) },
    { label: "Align/Distribute", submenu: alignDistributeRows(ctx) },
    { label: "Fix Model", run: () => void fixModel({ kind: "objects", objects }) },
    "-",
    { label: "Delete", shortcut: "DeleteSelected", run: () => void deleteSelection("list") },
    "-",
    ...filamentRows(ctx),
    { label: "Printable", checked: allPrint, run: () => void setPrintable(objects, !allPrint) },
    { label: "Auto Drop", checked: allDrop, run: () => void setAutoDrop(objects, !allDrop) },
    "-",
    ...processRows(ctx),
    "-",
    { label: "More", submenu: moreRows(ctx) },
  ];
}
