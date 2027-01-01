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
import { centerObject, deleteObject, dropObjects } from "../state/plates";
import { openObjectTable } from "../state/objectTable";

export function partMenuRows(ctx: MenuContext): MenuRow[] {
  const index = ctx.scene.objects.findIndex(({ id }) => id === ctx.objectId);
  const item = ctx.scene.objects[index];
  if (index < 0 || !item) return [];
  const seam = preciseSeamRows(ctx);
  return [
    { label: "Center", run: () => void centerObject(ctx.objectId) },
    { label: "Drop", run: () => void dropObjects([[index, ctx.instance ?? 0]]) },
    { label: "Transform", submenu: transformRows(ctx, true, true) },
    { label: "Align/Distribute", submenu: alignDistributeRows(ctx) },
    { label: "Modify", submenu: modifyRows(ctx, false) },
    "-",
    { label: "Delete", shortcut: "DeleteSelected", run: () => void deleteObject(ctx.objectId) },
    "-",
    { label: "Change Type", submenu: changeTypeRows(ctx) },
    ...filamentRows(ctx),
    ...(seam.length ? [{ label: "Precise Seam Type", submenu: seam }] : []),
    "-",
    ...processRows(ctx),
    { label: "Edit in Parameter Table", run: () => openObjectTable(ctx.objectId, ctx.volume) },
    "-",
    { label: "More", submenu: moreRows(ctx) },
  ];
}
