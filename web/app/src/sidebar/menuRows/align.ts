import type { MenuRow } from "../../shell/MenuRows";
import {
  alignBack,
  alignBottom,
  alignCenterX,
  alignCenterY,
  alignCenterZ,
  alignFront,
  alignLeft,
  alignRight,
  alignTop,
  distributeX,
  distributeY,
  distributeZ,
  mirrorInstance,
  mirrorParts,
  scaleToFit,
} from "../../state/plates";
import { alignParts, distributeParts, type AlignType, type DistributeType } from "../../state/partsOps";
import { partsSelection } from "../../state/partsSelection";
import { availableConversions, convertUnits } from "../../state/convertUnits";
import { objectIndex, targetsOf, type MenuContext } from "./context";

/** The selected part rows; an object or instance row is not a part selection (`Selection::Volume`). */
function selectedParts(ctx: MenuContext) {
  const parts = partsSelection(ctx.scene, targetsOf(ctx));
  return parts?.mode === "volume" ? parts : null;
}
export function partKeys(ctx: MenuContext): number[] {
  const parts = selectedParts(ctx);
  return parts ? parts.volumes.flatMap((volume) => [parts.object, volume, parts.instance]) : [];
}

export function transformRows(ctx: MenuContext, showMirror = true, scalable = true): MenuRow[] {
  const index = ctx.objectIndex;
  const parts = selectedParts(ctx);
  const keys = parts ? parts.volumes.flatMap((volume) => [parts.object, volume, parts.instance]) : [];
  const rows: MenuRow[] = [];
  if (showMirror) {
    rows.push({ heading: "Mirror:" });
    for (const [label, axis] of [
      ["Along X Axis", 0],
      ["Along Y Axis", 1],
      ["Along Z Axis", 2],
    ] as const)
      rows.push({
        label,
        title: `Mirror along the ${label.split(" ")[1]} axis`,
        disabled: ctx.busy,
        run: () => {
          if (parts) void mirrorParts(keys, axis);
          else void mirrorInstance({ object: index, instance: ctx.instance ?? 0 }, axis);
        },
      });
  }
  if (scalable) {
    if (rows.length) rows.push("-");
    rows.push({
      label: "Scale to build volume",
      title: "Scale the selection to fit the build volume",
      disabled: ctx.busy || parts !== null,
      run: () => {
        const targets = targetsOf(ctx);
        if (parts) return;
        const instances =
          targets.length === 1
            ? [{ object: index, instance: ctx.instance ?? 0 }]
            : targets.flatMap((target) => {
                const found = objectIndex(ctx.scene, target.object);
                const item = ctx.scene.objects[found];
                if (!item) return [];
                if (target.instance !== undefined) return [{ object: found, instance: target.instance }];
                return item.instances.map((_, instance) => ({ object: found, instance }));
              });
        void scaleToFit(instances);
      },
    });
    rows.push("-");
  }
  const conversions = availableConversions(ctx.scene, targetsOf(ctx));
  if (conversions.length) {
    if (rows.length && rows.at(-1) !== "-") rows.push("-");
    rows.push(
      ...conversions.map((action) => ({
        label: action.label,
        title: action.label,
        disabled: ctx.busy,
        run: () => void convertUnits(targetsOf(ctx), action.conversion),
      })),
    );
  }
  return rows;
}

const DISTRIBUTE: readonly [string, DistributeType, (objects: readonly number[]) => Promise<void>, string][] = [
  ["Distribute left-right", "x", distributeX, "Distribute the selected objects left-right"],
  ["Distribute front-back", "y", distributeY, "Distribute the selected objects front-back"],
  ["Distribute top-bottom", "z", distributeZ, "Distribute the selected objects top-bottom"],
];
const ALIGN: readonly [string, AlignType, (objects: readonly number[]) => Promise<void>, string, boolean?][] = [
  ["Align left", "left", alignLeft, "Align the selected objects to the left"],
  ["Align left-right center", "centerX", alignCenterX, "Align the selected objects to the left-right center"],
  ["Align right", "right", alignRight, "Align the selected objects to the right"],
  ["Align front", "front", alignFront, "Align the selected objects to the front"],
  ["Align front-back center", "centerY", alignCenterY, "Align the selected objects to the front-back center"],
  ["Align back", "back", alignBack, "Align the selected objects to the back"],
  ["Align bottom", "bottom", alignBottom, "Align the selected objects to the bottom", true],
  ["Align top-bottom center", "centerZ", alignCenterZ, "Align the selected objects to the top-bottom center", true],
  ["Align top", "top", alignTop, "Align the selected objects to the top", true],
];

export function alignDistributeRows(ctx: MenuContext): MenuRow[] {
  const targets = targetsOf(ctx);
  const parts = partsSelection(ctx.scene, targets);
  const wholeObjects =
    ctx.volume === undefined &&
    targets.length > 1 &&
    targets.every(({ volume, instance }) => volume === undefined && instance === undefined)
      ? [
          ...new Set(
            targets
              .map(({ object }) => ctx.scene.objects.findIndex(({ id }) => id === object))
              .filter((index) => index >= 0),
          ),
        ]
      : [];
  const objects = [...new Set(targets.map((t) => objectIndex(ctx.scene, t.object)).filter((i) => i >= 0))];
  const count = parts
    ? parts.count
    : wholeObjects.reduce((n, index) => n + (ctx.scene.objects[index]?.instances.length ?? 0), 0);
  const disabled = ctx.busy || (parts?.disabled ?? false);
  const zAllowed = parts ? true : !wholeObjects.some((i) => ctx.scene.objects[i]?.instances[0]?.auto_drop !== false);
  const rows: MenuRow[] = DISTRIBUTE.map(([label, type, run, title]) => ({
    label,
    title: parts ? title.replace("objects", "parts") : title,
    disabled: disabled || count < 3 || (type === "z" && !zAllowed),
    run: () => {
      if (parts) void distributeParts(parts.object, parts.instance, parts.volumes, parts.mode, type, "world");
      else void run(objects);
    },
  }));
  rows.push("-");
  for (const [label, type, run, title, z] of ALIGN)
    rows.push({
      label,
      title: parts ? title.replace("objects", "parts") : title,
      disabled: disabled || count < 2 || (!!z && !zAllowed),
      run: () => {
        if (parts) void alignParts(parts.object, parts.instance, parts.volumes, parts.mode, type, "selection", "world");
        else void run(objects);
      },
    });
  return rows;
}
