import type { FilamentSelection } from "../../state/filamentAssignment";
import type { MenuRow } from "../../shell/MenuRows";
import { fixModel } from "../../state/fixModel";
import { openSimplify } from "../../state/simplify";
import { smoothMesh } from "../../state/smoothMesh";
import { splitAvailability } from "../../state/split";
import { splitToObjects, splitToParts } from "../../state/platerOps";
import { useApp } from "../../state/store";
import { objectIndex, targetsOf, type MenuContext } from "./context";

export function modifyRows(ctx: MenuContext): MenuRow[] {
  const targets = targetsOf(ctx);
  const target = targets.length === 1 ? targets[0] : undefined;
  const split = target ? splitAvailability(ctx.scene, [target]) : null;
  const item = ctx.scene.objects[ctx.objectIndex]!;
  const rows: MenuRow[] = [
    { heading: "Split:" },
    {
      label: "To Objects",
      title: "Split the selected object into multiple objects",
      disabled: ctx.busy || !split?.toObjects,
      run: () => split && void splitToObjects(split.object),
    },
    {
      label: "To Parts",
      title: "Split the selected object into multiple parts",
      disabled: ctx.busy || !split?.toParts,
      run: () => split && void splitToParts(split.object, split.volumeIndex),
    },
    "-",
  ];
  if (target) {
    const open = useApp.getState().simplify !== null;
    rows.push({
      label: "Simplify Model",
      title: "Simplify the selected object",
      disabled: ctx.busy || open,
      run: () => openSimplify(ctx.objectId, ctx.volume),
    });
    const targetExists = ctx.volume === undefined || item.volumes.some(({ id }) => id === ctx.volume);
    rows.push({
      label: "Subdivision mesh (Lost color)",
      title: "Subdivision mesh (Lost color)",
      disabled: ctx.busy || !targetExists || item.openEdges > 0,
      run: () => void smoothMesh(ctx.objectId, ctx.volume),
    });
    rows.push("-");
  }
  const volumeIndices =
    targets.length > 0 && targets.every((t) => t.volume !== undefined && t.object === ctx.objectId)
      ? [...new Set(targets.map((t) => item.volumes.findIndex(({ id }) => id === t.volume)))].filter((i) => i >= 0)
      : [];
  let fix: (() => Promise<void>) | null = null;
  if (volumeIndices.length > 0) {
    fix = () => fixModel({ kind: "volumes", object: ctx.objectIndex, volumes: volumeIndices });
  } else if (ctx.volume !== undefined) {
    const volumeIndex = item.volumes.findIndex(({ id }) => id === ctx.volume);
    if (volumeIndex >= 0) fix = () => fixModel({ kind: "volumes", object: ctx.objectIndex, volumes: [volumeIndex] });
  } else if (targets.length > 1) {
    fix = () => fixModel({ kind: "objects", objects: objectsOf(ctx, targets) });
  } else {
    fix = () => fixModel({ kind: "objects", objects: [ctx.objectIndex] });
  }
  if (fix) {
    rows.push({
      label: "Fix Model",
      title: "Fix Model",
      disabled: ctx.busy,
      run: () => void fix!(),
    });
  }
  return rows;
}

function objectsOf(ctx: MenuContext, targets: readonly FilamentSelection[]) {
  return [...new Set(targets.map((t) => objectIndex(ctx.scene, t.object)).filter((i) => i >= 0))];
}
