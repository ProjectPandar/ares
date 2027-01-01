import type { MenuRow } from "../../shell/MenuRows";
import { changeInstances } from "../../state/plates";
import { fillBedWithCopies, fillBedWithInstances } from "../../state/fillBedOps";
import { separateInstances } from "../../state/menuCommands";
import { instanceEdits } from "../instanceEdits";
import { targetsOf, type MenuContext } from "./context";

export function instancesRows(ctx: MenuContext): MenuRow[] {
  const index = ctx.objectIndex;
  const item = ctx.scene.objects[index]!;
  const targets = targetsOf(ctx);
  const own = targets.filter((t) => t.object === ctx.objectId && t.volume === undefined);
  const whole = own.some((t) => t.instance === undefined);
  const selected = whole
    ? item.instances.map((_, i) => i)
    : [...new Set(own.flatMap((t) => (typeof t.instance === "number" ? [t.instance] : [])))];
  const all = selected.length === item.instances.length && item.instances.length > 0;
  const edits = instanceEdits(item);
  const fillDisabled = ctx.busy || !edits.add || item.isCut === true;
  return [
    {
      label: "Add instance",
      title: "Add one more instance of the selected object",
      shortcut: "AddInstance",
      disabled: ctx.busy || !edits.add,
      run: () => void changeInstances(index, true),
    },
    {
      label: "Remove instance",
      title: "Remove one instance of the selected object",
      shortcut: "RemoveInstance",
      disabled: ctx.busy || !edits.remove,
      run: () => void changeInstances(index, false),
    },
    {
      label: "Set number of instances...",
      title: "Change the number of instances of the selected object",
      disabled: ctx.busy || !edits.add,
      run: () => ctx.onCopies?.(),
    },
    {
      label: "Fill bed with copies",
      title: "Fill the remaining area of bed with copies of the selected object",
      disabled: fillDisabled,
      run: () => void fillBedWithCopies(index, ctx.instance ?? 0),
    },
    {
      label: "Fill bed with instances...",
      title: "Fill the remaining area of bed with instances of the selected object",
      disabled: fillDisabled,
      run: () => void fillBedWithInstances(index, ctx.instance ?? 0),
    },
    "-",
    {
      label: all ? "Set as Individual Objects" : "Set as An Individual Object",
      title: all ? "Set as Individual Objects" : "Set as An Individual Object",
      disabled: ctx.busy || !edits.separate || selected.length === 0,
      run: () => void separateInstances(index, selected),
    },
  ];
}
