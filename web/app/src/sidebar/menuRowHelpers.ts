import type { Scene, SceneObject } from "@ares-slicer/wasm";
import type { MenuRow } from "../shell/MenuRows";
import { activeFilamentNames, assignFilament, type FilamentSelection } from "../state/filamentAssignment";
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
  changeInstances,
  distributeX,
  distributeY,
  distributeZ,
  mirrorInstance,
  scaleToFit,
} from "../state/plates";
import { alignParts, distributeParts } from "../state/partsOps";
import { partsSelection } from "../state/partsSelection";
import { fillBedWithInstances } from "../state/fillBedOps";
import { fixModel } from "../state/fixModel";
import { openSimplify } from "../state/simplify";
import { smoothMesh } from "../state/smoothMesh";
import {
  copyProcessSettings,
  pasteProcessSettings,
  processSettingsKind,
  type ProcessSettingsTarget,
} from "../state/processSettings";
import { separateInstances } from "../state/menuCommands";
import { replace3dFile } from "../state/replace3d";
import { splitAvailability } from "../state/split";
import { splitToObjects, splitToParts } from "../state/platerOps";
import { instanceEdits } from "./instanceEdits";
import { addPart, PRIMITIVE_SHAPES, CHANGE_TYPES, PRECISE_SEAM_TYPES, setPartType } from "../state/parts";
import { useApp } from "../state/store";
import type { ProcessSettingsClipboard } from "@ares-slicer/wasm";

export type MenuContext = {
  scene: Scene;
  selection: readonly FilamentSelection[];
  clipboard: ProcessSettingsClipboard | null;
  objectId: number;
  volume?: number;
  instance?: number;
  slicing: boolean;
  busy: boolean;
  clones?: (object: number, instance?: number) => void;
  onCopies?: () => void;
  openReplace?: (object: number, volume: number) => void;
};

export const selectedObject = (scene: Scene, objectId: number) => scene.objects.find(({ id }) => id === objectId);
export const objectIndex = (scene: Scene, objectId: number) => scene.objects.findIndex(({ id }) => id === objectId);
export const targetVolume = (object: SceneObject | undefined, volumeId?: number) =>
  volumeId === undefined ? undefined : object?.volumes.find(({ id }) => id === volumeId);

export function targetsOf(ctx: MenuContext) {
  const own = ctx.selection.some((item) => item.object === ctx.objectId && item.volume === ctx.volume);
  return own ? [...ctx.selection] : [{ object: ctx.objectId, volume: ctx.volume, instance: ctx.instance }];
}

export function processTargets(ctx: MenuContext): ProcessSettingsTarget[] {
  const result: ProcessSettingsTarget[] = [];
  for (const target of targetsOf(ctx)) {
    const object = objectIndex(ctx.scene, target.object);
    if (object < 0) continue;
    if (target.volume === undefined) result.push({ object });
    else {
      const volume = ctx.scene.objects[object].volumes.findIndex(({ id }) => id === target.volume);
      if (volume >= 0) result.push({ object, volume });
    }
  }
  return result;
}

export function processRows(ctx: MenuContext): MenuRow[] {
  const targets = processTargets(ctx);
  if (!targets.length) return [];
  const canPaste = ctx.clipboard !== null && ctx.clipboard.kind === processSettingsKind(targets[0]!);
  return [
    {
      label: "Edit Process Settings",
      run: () => document.querySelector<HTMLButtonElement>('[aria-label="Object process settings"]')?.click(),
    },
    {
      label: "Copy Process Settings",
      run: () => void copyProcessSettings(targets),
      reason: targets.length !== 1 ? "Select one object or part." : undefined,
    },
    {
      label: "Paste Process Settings",
      run: () => void pasteProcessSettings(targets),
      reason: canPaste ? undefined : "Copy process settings first.",
    },
  ];
}

export function filamentRows(ctx: MenuContext): MenuRow[] {
  const names = activeFilamentNames(useApp.getState().presetSelection, ctx.scene);
  if (names.length < 2) return [];
  const targets = targetsOf(ctx);
  if (targets.every(({ instance, object }) => instance !== undefined && object === targets[0]!.object)) return [];
  const volumes = targets.map(({ object, volume }) => targetVolume(selectedObject(ctx.scene, object), volume));
  const modifier = volumes.some((volume) => volume?.type === "ParameterModifier");
  if (
    !targets.some(
      ({ volume }, i) =>
        volume === undefined || volumes[i]?.type === "ModelPart" || volumes[i]?.type === "ParameterModifier",
    )
  )
    return [];
  const label = targets.length === 1 ? "Change Filament" : "Set Filament for selected items";
  return [
    {
      label,
      submenu: [
        ...(modifier ? [{ label: "Default", run: () => void assignFilament({ targets }, 0) }] : []),
        ...names.map((name, index) => ({
          label: name || `Filament ${index + 1}`,
          run: () => void assignFilament({ targets }, index + 1),
        })),
      ],
    },
  ];
}

export function instancesRows(ctx: MenuContext): MenuRow[] {
  const object = objectIndex(ctx.scene, ctx.objectId);
  const item = ctx.scene.objects[object];
  if (object < 0 || !item) return [];
  const targets = targetsOf(ctx);
  const own = targets.filter((t) => t.object === ctx.objectId && t.volume === undefined);
  const whole = own.some((t) => t.instance === undefined);
  const selected = whole
    ? item.instances.map((_, i) => i)
    : [...new Set(own.flatMap((t) => (typeof t.instance === "number" ? [t.instance] : [])))];
  const all = selected.length === item.instances.length && item.instances.length > 0;
  const edits = instanceEdits(item);
  return [
    {
      label: "Add instance",
      shortcut: "AddInstance",
      run: () => void changeInstances(object, true),
      reason: edits.add ? undefined : "No more instances.",
    },
    {
      label: "Remove instance",
      shortcut: "RemoveInstance",
      run: () => void changeInstances(object, false),
      reason: edits.remove ? undefined : "Cannot remove.",
    },
    {
      label: "Set number of instances...",
      run: () => ctx.onCopies?.(),
      reason: edits.add ? undefined : "No more instances.",
    },
    {
      label: "Fill bed with instances...",
      run: () => void fillBedWithInstances(object, ctx.instance ?? 0),
      reason: edits.add && !item.isCut ? undefined : "Cannot fill.",
    },
    "-",
    {
      label: all ? "Set as Individual Objects" : "Set as An Individual Object",
      run: () => void separateInstances(object, selected),
      reason: edits.separate && selected.length ? undefined : "Cannot separate.",
    },
  ];
}

export function transformRows(ctx: MenuContext, showMirror = true, scalable = true): MenuRow[] {
  const rows: MenuRow[] = [];
  if (showMirror) {
    rows.push({ label: "Mirror:", reason: "Mirror axis" });
    for (const [label, axis] of [
      ["Along X Axis", 0],
      ["Along Y Axis", 1],
      ["Along Z Axis", 2],
    ] as const)
      rows.push({
        label,
        title: `Mirror along the ${label.split(" ")[1]} axis`,
        run: () => void mirrorInstance({ object: ctx.objectId, instance: ctx.instance ?? 0 }, axis),
      });
  }
  if (scalable) {
    if (rows.length) rows.push("-");
    rows.push({
      label: "Scale to build volume",
      title: "Scale an object to fit the build volume",
      run: () => void scaleToFit({ object: ctx.objectId, instance: ctx.instance ?? 0 }),
    });
  }
  return rows;
}

const DISTRIBUTE: readonly [string, "x" | "y" | "z", (objects: readonly number[]) => Promise<void>][] = [
  ["Distribute left-right", "x", distributeX],
  ["Distribute front-back", "y", distributeY],
  ["Distribute top-bottom", "z", distributeZ],
];
const ALIGN: readonly [string, string, (objects: readonly number[]) => Promise<void>, boolean?][] = [
  ["Align left", "left", alignLeft],
  ["Align left-right center", "centerX", alignCenterX],
  ["Align right", "right", alignRight],
  ["Align front", "front", alignFront],
  ["Align front-back center", "centerY", alignCenterY],
  ["Align back", "back", alignBack],
  ["Align bottom", "bottom", alignBottom, true],
  ["Align top-bottom center", "centerZ", alignCenterZ, true],
  ["Align top", "top", alignTop, true],
];

export function alignDistributeRows(ctx: MenuContext): MenuRow[] {
  const targets = targetsOf(ctx);
  const parts = partsSelection(ctx.scene, targets);
  const objects = [...new Set(targets.map((t) => objectIndex(ctx.scene, t.object)).filter((i) => i >= 0))];
  const count = parts
    ? parts.count
    : targets.reduce((n, t) => n + (selectedObject(ctx.scene, t.object)?.instances.length ?? 0), 0);
  const disabled = ctx.slicing || (parts?.disabled ?? false);
  const zAllowed = parts ? true : !objects.some((i) => ctx.scene.objects[i]?.instances[0]?.auto_drop !== false);
  const rows: MenuRow[] = DISTRIBUTE.map(([label, type, run]) => ({
    label,
    reason: disabled || count < 3 || (type === "z" && !zAllowed) ? "Select at least three." : undefined,
    run: () => {
      if (parts) void distributeParts(parts.object, parts.instance, parts.volumes, parts.mode, type, "world");
      else void run(objects);
    },
  }));
  rows.push("-");
  for (const [label, type, run, z] of ALIGN)
    rows.push({
      label,
      reason: disabled || count < 2 || (!!z && !zAllowed) ? "Select at least two." : undefined,
      run: () => {
        if (parts)
          void alignParts(parts.object, parts.instance, parts.volumes, parts.mode, type as never, "selection", "world");
        else void run(objects);
      },
    });
  return rows;
}

export function modifyRows(ctx: MenuContext, meshBoolean = false): MenuRow[] {
  void meshBoolean;
  const target = targetsOf(ctx)[0];
  const split = target ? splitAvailability(ctx.scene, [target]) : null;
  const volume = targetVolume(selectedObject(ctx.scene, ctx.objectId), ctx.volume);
  const item = selectedObject(ctx.scene, ctx.objectId);
  if (!item) return [];
  const rows: MenuRow[] = [
    { label: "Split:", reason: "Split mode" },
    {
      label: "To Objects",
      title: "Split the selected object into multiple objects",
      reason: split?.toObjects ? undefined : "Cannot split.",
      run: () => split && void splitToObjects(split.object),
    },
    {
      label: "To Parts",
      title: "Split the selected object into multiple parts",
      reason: split?.toParts ? undefined : "Cannot split.",
      run: () => split && void splitToParts(split.object, split.volumeIndex),
    },
  ];
  rows.push("-");
  rows.push({
    label: "Simplify Model",
    reason: ctx.busy || !item ? "Cannot simplify." : undefined,
    run: () => openSimplify(ctx.objectId, volume?.id),
  });
  rows.push({
    label: "Subdivision mesh (Lost color)",
    reason: ctx.busy || !item || item.openEdges > 0 ? "Cannot subdivide." : undefined,
    run: () => void smoothMesh(ctx.objectId, volume?.id),
  });
  rows.push("-");
  rows.push({
    label: "Fix Model",
    reason: ctx.busy || !item ? "Cannot fix." : undefined,
    run: () => {
      if (ctx.volume !== undefined)
        void fixModel({
          kind: "volumes",
          object: objectIndex(ctx.scene, ctx.objectId),
          volumes: [
            Math.max(
              0,
              item.volumes.findIndex(({ id }) => id === ctx.volume),
            ),
          ],
        });
      else void fixModel({ kind: "objects", objects: [objectIndex(ctx.scene, ctx.objectId)] });
    },
  });
  return rows;
}

export function addVolumeRows(objectId: number, instance: number, typeName: string, load: () => void): MenuRow[] {
  const rows: MenuRow[] = [
    { label: "Load...", run: load },
    "-",
    ...PRIMITIVE_SHAPES.map((shape) => ({
      label: shape,
      run: () => void addPart(objectId, instance, shape, typeName as never),
    })),
    "-",
    { label: "Add Text", reason: "Text tools are not available in this branch." },
    { label: "Add SVG", reason: "SVG tools are not available in this branch." },
  ];
  return rows;
}

export function changeTypeRows(ctx: MenuContext): MenuRow[] {
  const targets = targetsOf(ctx);
  const volumes = targets.map((t) => targetVolume(selectedObject(ctx.scene, t.object), t.volume));
  const anyTextOrSvg = volumes.some((v) => v?.isText || v?.isSvg);
  return CHANGE_TYPES.map(({ label, type }) => {
    const blocked = anyTextOrSvg && type !== "ModelPart" && type !== "NegativeVolume" && type !== "ParameterModifier";
    const checked =
      type === "PreciseSeam"
        ? volumes.some((v) => v?.preciseSeam !== undefined && v?.preciseSeam !== null)
        : volumes.some((v) => !v?.preciseSeam && (v?.preciseSeam ? "PreciseSeam" : v?.type) === type);
    return {
      label,
      checked,
      run: () => void setPartType(targets, type),
      reason: blocked ? "Not for text or SVG." : undefined,
    };
  });
}

export function preciseSeamRows(ctx: MenuContext): MenuRow[] {
  const volumes = targetsOf(ctx).map((t) => targetVolume(selectedObject(ctx.scene, t.object), t.volume));
  if (!volumes.length || !volumes.every((v) => v?.preciseSeam !== undefined && v?.preciseSeam !== null)) return [];
  return PRECISE_SEAM_TYPES.map(({ label, type, wire }) => ({
    label,
    checked: volumes.some((v) => v?.preciseSeam === wire),
    run: () => void setPartType(targetsOf(ctx), type),
  }));
}

export function moreRows(ctx: MenuContext): MenuRow[] {
  if (!ctx.openReplace) return [];
  const item = selectedObject(ctx.scene, ctx.objectId);
  const volume = ctx.volume ?? (item?.volumes.length === 1 ? item.volumes[0]?.id : undefined);
  if (volume === undefined) return [];
  return [
    {
      label: "Replace 3D file...",
      title: "Replace the selected part with a new 3D file",
      run: () => ctx.openReplace?.(ctx.objectId, volume),
    },
  ];
}

export function chooseReplacementFile(object: number, volume: number, onClose: () => void) {
  const input = document.createElement("input");
  input.type = "file";
  input.accept = ".stl,.oltp,.obj,.amf,.drc,.3mf,.step,.stp,.scad,.zip";
  input.onchange = () => {
    const file = input.files?.[0];
    if (!file) return;
    onClose();
    void replace3dFile(object, volume, file);
  };
  input.click();
}
