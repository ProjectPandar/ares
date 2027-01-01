import type { MenuRow } from "../shell/MenuRows";
import {
  alignDistributeRows,
  changeTypeRows,
  filamentRows,
  modifyRows,
  moreRows,
  preciseSeamRows,
  processRows,
  type MenuContext,
} from "./menuRowHelpers";
import { dropParts } from "../state/partsOps";
import { setAutoDrop } from "../state/printable";
import { deleteSelection } from "../state/clipboard";
import { openObjectTable } from "../state/objectTable";
import { useApp } from "../state/store";

export function partMenuRows(ctx: MenuContext): MenuRow[] {
  const index = ctx.objectIndex;
  const item = ctx.scene.objects[index];
  if (index < 0 || !item) return [];
  const seam = preciseSeamRows(ctx);
  const volumeIndex = item.volumes.findIndex(({ id }) => id === ctx.volume);
  const rows: MenuRow[] = [
    {
      label: "Rename",
      title: "Rename the selected part",
      disabled: ctx.busy,
      run: () =>
        useApp.setState({
          renameDialog: {
            object: index,
            volume: ctx.volume,
            name: volumeIndex >= 0 ? item.volumes[volumeIndex]!.name : "",
          },
        }),
    },
    {
      label: "Drop",
      title: "Drop the selected part to the build plate",
      disabled: ctx.busy || !ctx.drop.dropEnabled || ctx.drop.volumeParts.length === 0,
      run: () => void dropParts(ctx.drop.volumeParts),
    },
    {
      label: "Auto Drop",
      title: "Automatically drops the selected parts to the build plate",
      checked: ctx.drop.volumeAutoDrop,
      disabled: ctx.busy,
      run: () => void setAutoDrop(ctx.drop.volumeObjects, !ctx.drop.volumeAutoDrop),
    },
    {
      label: "Align/Distribute",
      title: "Align and distribute parts",
      disabled: ctx.busy,
      submenu: alignDistributeRows(ctx),
    },
    { label: "Modify", title: "Modify", submenu: modifyRows(ctx) },
    "-",
    {
      label: "Delete",
      title: "Delete the selected object",
      shortcut: "DeleteSelected",
      disabled: ctx.busy,
      run: () => void deleteSelection("list"),
    },
    "-",
    {
      label: "Change Type",
      title: "Change part type",
      disabled: ctx.busy,
      submenu: changeTypeRows(ctx),
    },
    ...filamentRows(ctx),
    ...(seam.length
      ? [
          {
            label: "Precise Seam Type",
            title: "Choose precise seam subtype",
            disabled: ctx.busy,
            submenu: seam,
          },
        ]
      : []),
    "-",
    ...processRows(ctx),
    {
      label: "Edit in Parameter Table",
      title: "Edit in Parameter Table",
      disabled: ctx.busy || ctx.selection.length !== 1,
      run: () => openObjectTable(ctx.objectId, ctx.volume),
    },
    "-",
  ];
  const more = moreRows(ctx);
  if (more.length) rows.push({ label: "More", title: "More", submenu: more });
  return rows;
}
