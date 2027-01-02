import type { MenuRow } from "../shell/MenuRows";
import { alignDistributeRows, partKeys, transformRows } from "./menuRows/align";
import { type MenuContext } from "./menuRows/context";
import { filamentRows } from "./menuRows/filament";
import { modifyRows } from "./menuRows/modify";
import { moreRows } from "./menuRows/more";
import { processRows } from "./menuRows/process";
import { changeTypeRows, preciseSeamRows } from "./menuRows/volumes";
import { dropParts } from "../state/partsOps";
import { deleteSelection } from "../state/clipboard";
import { openObjectTable } from "../state/objectTable";
import { centerParts } from "../state/plates";
import { useApp } from "../state/store";

export function partMenuRows(ctx: MenuContext): MenuRow[] {
  const index = ctx.objectIndex;
  const item = ctx.scene.objects[index];
  if (index < 0 || !item) return [];
  const seam = preciseSeamRows(ctx);
  const transform = transformRows(ctx, true, !(ctx.editText || ctx.editSvg));
  const keys = partKeys(ctx);
  const volumeIndex = item.volumes.findIndex(({ id }) => id === ctx.volume);
  const rows: MenuRow[] = [
    ...(ctx.editText
      ? [
          {
            label: "Edit text",
            title: "Edit text",
            disabled: ctx.busy,
            run: () => void import("../state/embossController").then((m) => m.requestEmbossOpen()),
          },
        ]
      : []),
    ...(ctx.editSvg
      ? [
          {
            label: "Edit SVG",
            title: "Edit SVG",
            disabled: ctx.busy,
            run: () => void import("../state/svgController").then((m) => m.requestSvgOpen()),
          },
        ]
      : []),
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
      label: "Center",
      title: "Center the selected parts on their plate",
      disabled: ctx.busy || keys.length === 0,
      run: () => void centerParts(keys),
    },
    {
      label: "Drop",
      title: "Drop the selected part to the build plate",
      disabled: ctx.busy || !ctx.drop.dropEnabled || ctx.drop.volumeParts.length === 0,
      run: () => void dropParts(ctx.drop.volumeParts),
    },
    ...(transform.length ? [{ label: "Transform", title: "Transform", submenu: transform }] : []),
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
    ...filamentRows(ctx),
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
