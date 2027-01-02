import type { MenuRow } from "../shell/MenuRows";
import { alignDistributeRows, partKeys, transformRows } from "./menuRows/align";
import { type MenuContext } from "./menuRows/context";
import { filamentRows } from "./menuRows/filament";
import { modifyRows } from "./menuRows/modify";
import { moreRows } from "./menuRows/more";
import { processRows } from "./menuRows/process";
import { changeTypeRows, preciseSeamRows } from "./menuRows/volumes";
import { centerObjects, centerParts, dropObjects } from "../state/plates";
import { dropParts } from "../state/partsOps";
import { assembleAvailability, assembleSelection } from "../state/assemble";
import { deleteSelection } from "../state/clipboard";
import { setAutoDrop, setPrintable } from "../state/printable";
import { fixModel } from "../state/fixModel";

export function selectionMenuRows(ctx: MenuContext): MenuRow[] {
  const targets = ctx.selection.length ? ctx.selection : [];
  const objects = [
    ...new Set(targets.map((t) => ctx.scene.objects.findIndex(({ id }) => id === t.object)).filter((i) => i >= 0)),
  ];
  const parts = targets.length > 0 && targets.every((t) => t.volume !== undefined);
  const allPrint = objects.every((i) => ctx.scene.objects[i]?.instances[0]?.printable === true);
  const allDrop = objects.every((i) => ctx.scene.objects[i]?.instances[0]?.auto_drop !== false);
  if (parts) {
    const seam = preciseSeamRows(ctx);
    const transform = transformRows(ctx, false, true);
    const keys = partKeys(ctx);
    const rows: MenuRow[] = [
      {
        label: "Center",
        title: "Center the selected parts on their plate",
        disabled: ctx.busy || keys.length === 0,
        run: () => void centerParts(keys),
      },
      {
        label: "Drop",
        title: "Drop the selected parts to the build plate",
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
      ...filamentRows(ctx),
      { label: "Change Type", title: "Change part type", disabled: ctx.busy, submenu: changeTypeRows(ctx) },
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
      {
        label: "Auto Drop",
        title: "Automatically drops the selected parts to the build plate",
        checked: ctx.drop.volumeAutoDrop,
        disabled: ctx.busy,
        run: () => void setAutoDrop(ctx.drop.volumeObjects, !ctx.drop.volumeAutoDrop),
      },
      "-",
      ...processRows(ctx),
    ];
    const more = moreRows(ctx);
    if (more.length) rows.push("-", { label: "More", title: "More", submenu: more });
    return rows;
  }
  const assemble = assembleAvailability(ctx.scene, [...targets]);
  const rows: MenuRow[] = [];
  if (assemble)
    rows.push(
      {
        label: "Assemble",
        title: "Assemble the selected objects into an object with multiple parts",
        disabled: ctx.busy,
        run: () => void assembleSelection(),
      },
      "-",
    );
  rows.push(
    {
      label: "Center",
      title: "Center the selected objects on their plate",
      disabled: ctx.busy,
      run: () => void centerObjects(objects),
    },
    {
      label: "Drop",
      title: "Drop the selected objects to the build plate",
      disabled: ctx.busy || !ctx.drop.dropEnabled || ctx.drop.dropSelection.length === 0,
      run: () => void dropObjects(ctx.drop.dropSelection),
    },
    { label: "Transform", title: "Transform", submenu: transformRows(ctx, false, true) },
    {
      label: "Align/Distribute",
      title: "Align and distribute objects",
      disabled: ctx.busy,
      submenu: alignDistributeRows(ctx),
    },
    {
      label: "Fix Model",
      title: "Fix Model",
      disabled: ctx.busy,
      run: () => void fixModel({ kind: "objects", objects }),
    },
    "-",
    {
      label: "Delete",
      title: "Delete the selected object",
      shortcut: "DeleteSelected",
      disabled: ctx.busy,
      run: () => void deleteSelection("canvas"),
    },
    "-",
    ...filamentRows(ctx),
    {
      label: "Printable",
      title: "Toggle printable for the selected objects",
      shortcut: "TogglePrintable",
      checked: allPrint,
      disabled: ctx.busy,
      run: () => void setPrintable(objects, !allPrint),
    },
    {
      label: "Auto Drop",
      title: "Automatically drops the selected objects to the build plate",
      shortcut: "ToggleAutoDrop",
      checked: allDrop,
      disabled: ctx.busy,
      run: () => void setAutoDrop(objects, !allDrop),
    },
    "-",
    ...processRows(ctx),
    "-",
  );
  const more = moreRows(ctx);
  if (more.length) rows.push({ label: "More", title: "More", submenu: more });
  return rows;
}
