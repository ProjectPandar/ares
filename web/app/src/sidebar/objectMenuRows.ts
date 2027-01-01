import type { MenuRow } from "../shell/MenuRows";
import { transformRows, alignDistributeRows } from "./menuRows/align";
import { type MenuContext } from "./menuRows/context";
import { filamentRows } from "./menuRows/filament";
import { instancesRows } from "./menuRows/instances";
import { modifyRows } from "./menuRows/modify";
import { moreRows } from "./menuRows/more";
import { flushRows, processRows } from "./menuRows/process";
import { addVolumeRows } from "./menuRows/volumes";
import { ADD_VOLUME_TYPES } from "../state/parts";
import { centerObject, deleteInstance, deleteObject, dropObjects } from "../state/plates";
import { toggleAutoDrop, togglePrintable } from "../state/printable";
import { addHeightRangeModifier } from "../state/layerRanges";
import { openObjectTable } from "../state/objectTable";
import { invalidateCut } from "../state/menuCommands";
import { useApp } from "../state/store";

export function objectMenuRows(ctx: MenuContext): MenuRow[] {
  const index = ctx.objectIndex;
  const item = ctx.scene.objects[index]!;
  const instance = ctx.instance;
  const current = item.instances[instance ?? 0];
  const rows: MenuRow[] = [];
  if (item.isCut === true)
    rows.push({
      label: "Invalidate cut info",
      title: "Invalidate cut info",
      disabled: ctx.busy,
      run: () => void invalidateCut(index),
    });
  if (ctx.editText)
    rows.push({
      label: "Edit text",
      title: "Edit text",
      disabled: ctx.busy,
      run: () => {
        useApp.getState();
        void import("../state/embossController").then((m) => m.requestEmbossOpen());
      },
    });
  if (ctx.editSvg)
    rows.push({
      label: "Edit SVG",
      title: "Edit SVG",
      disabled: ctx.busy,
      run: () => {
        void import("../state/svgController").then((m) => m.requestSvgOpen());
      },
    });
  rows.push({
    label: "Rename",
    title: "Rename the selected object",
    disabled: ctx.busy,
    run: () => useApp.setState({ renameDialog: { object: index, name: item.name } }),
  });
  rows.push(
    {
      label: "Clone",
      title: instance === undefined ? "Clone the selected object" : "Clone the selected instance",
      shortcut: "CloneSelected",
      disabled: ctx.busy,
      run: () => ctx.onClone?.(index, instance),
    },
    { label: "Instances", title: "Instances", submenu: instancesRows(ctx) },
    "-",
    {
      label: "Center",
      title: "Center the selected object on its plate",
      disabled: ctx.busy,
      run: () => void centerObject(index),
    },
    {
      label: "Drop",
      title: "Drop the selected object to the build plate",
      disabled: ctx.busy || !ctx.drop.dropEnabled || ctx.drop.dropSelection.length === 0,
      run: () => void dropObjects(ctx.drop.dropSelection),
    },
    { label: "Transform", title: "Transform", submenu: transformRows(ctx, true, true) },
    {
      label: "Align/Distribute",
      title: "Align and distribute objects",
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
      run: () => void (instance === undefined ? deleteObject(index) : deleteInstance(index, instance)),
    },
    "-",
    ...ADD_VOLUME_TYPES.map(({ label, type }) => ({
      label,
      title: label,
      disabled: ctx.busy,
      submenu: addVolumeRows(ctx.objectId, instance ?? 0, type, ctx.busy),
    })),
    {
      label: "Height Range Modifier",
      title: "Height Range Modifier",
      disabled: ctx.busy,
      run: () => void addHeightRangeModifier(ctx.objectId),
    },
    ...filamentRows(ctx),
    ...flushRows(ctx),
    {
      label: "Printable",
      title: "Toggle printable for the selected object",
      shortcut: "TogglePrintable",
      checked: current?.printable ?? false,
      disabled: ctx.busy || !current,
      run: () => void togglePrintable({ object: index, instance }),
    },
    {
      label: "Auto Drop",
      title: "Automatically drops the selected object to the build plate",
      shortcut: "ToggleAutoDrop",
      checked: item.instances[0]?.auto_drop ?? true,
      disabled: ctx.busy || !item.instances[0],
      run: () => void toggleAutoDrop([index]),
    },
    "-",
    ...processRows(ctx),
    {
      label: "Edit in Parameter Table",
      title: "Edit in Parameter Table",
      disabled: ctx.busy || ctx.selection.length !== 1,
      run: () => openObjectTable(ctx.objectId, ctx.volume),
    },
    "-",
  );
  const more = moreRows(ctx);
  if (more.length) rows.push({ label: "More", title: "More", submenu: more });
  return rows;
}
