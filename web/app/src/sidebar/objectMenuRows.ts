import type { MenuRow } from "../shell/MenuRows";
import {
  selectedObject,
  type MenuContext,
  addVolumeRows,
  alignDistributeRows,
  filamentRows,
  instancesRows,
  modifyRows,
  moreRows,
  processRows,
  transformRows,
} from "./menuRowHelpers";
import { centerObject, dropObjects, scaleToFit } from "../state/plates";
import { addHeightRangeModifier } from "../state/layerRanges";
import { addPartFiles } from "../state/parts";
import { openObjectTable } from "../state/objectTable";
import { deleteObject } from "../state/plates";
import { cloneObjects } from "../state/clipboard";
import { toggleAutoDrop, togglePrintable } from "../state/printable";

export function objectMenuRows(ctx: MenuContext): MenuRow[] {
  const index = ctx.scene.objects.findIndex(({ id }) => id === ctx.objectId);
  const item = ctx.scene.objects[index];
  if (index < 0 || !item) return [];
  const edits = { add: item.instances.length > 0 };
  const pickFile = (typeName: string) => () => {
    const input = document.createElement("input");
    input.type = "file";
    input.accept = ".stl,.oltp,.obj,.amf,.drc";
    input.multiple = true;
    input.onchange = () => {
      const files = [...(input.files ?? [])];
      if (files.length) void addPartFiles(ctx.objectId, ctx.instance ?? 0, typeName as never, files);
    };
    input.click();
  };
  const rows: MenuRow[] = [
    { label: "Clone", shortcut: "CloneSelected", run: () => cloneObjects([[index, ctx.instance ?? 0]]) },
    { label: "Instances", submenu: instancesRows(ctx) },
    "-",
    { label: "Center", run: () => void centerObject(ctx.objectId) },
    { label: "Drop", run: () => void dropObjects([[index, ctx.instance ?? 0]]) },
    { label: "Transform", submenu: transformRows(ctx, true, true) },
    { label: "Align/Distribute", submenu: alignDistributeRows(ctx) },
    { label: "Modify", submenu: modifyRows(ctx, true) },
    "-",
    { label: "Delete", shortcut: "DeleteSelected", run: () => void deleteObject(ctx.objectId) },
    "-",
    ...[
      "Add Part",
      "Add Negative Part",
      "Add Modifier",
      "Add Support Blocker",
      "Add Support Enforcer",
      "Add Precise Seam",
    ].map((label, i) => ({
      label,
      submenu: addVolumeRows(
        ctx.objectId,
        ctx.instance ?? 0,
        ["ModelPart", "NegativeVolume", "ParameterModifier", "SupportBlocker", "SupportEnforcer", "PreciseSeam"][i]!,
        pickFile(
          ["ModelPart", "NegativeVolume", "ParameterModifier", "SupportBlocker", "SupportEnforcer", "PreciseSeam"][i]!,
        ),
      ),
    })),
    { label: "Height Range Modifier", run: () => void addHeightRangeModifier(ctx.objectId) },
    ...filamentRows(ctx),
    {
      label: "Printable",
      checked: item.instances[ctx.instance ?? 0]?.printable ?? false,
      run: () => void togglePrintable({ object: ctx.objectId, instance: ctx.instance }),
    },
    {
      label: "Auto Drop",
      checked: item.instances[0]?.auto_drop ?? true,
      run: () => void toggleAutoDrop([ctx.objectId]),
    },
    "-",
    ...processRows(ctx),
    { label: "Edit in Parameter Table", run: () => openObjectTable(ctx.objectId, ctx.volume) },
    "-",
    { label: "More", submenu: moreRows(ctx) },
  ];
  void edits;
  void scaleToFit;
  void selectedObject;
  return rows;
}
