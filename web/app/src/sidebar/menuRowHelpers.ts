import type { PartVolumeType, PrimitiveShape, ProcessSettingsClipboard, Scene, SceneObject } from "@ares-slicer/wasm";
import type { MenuRow } from "../shell/MenuRows";
import { activeFilamentNames, assignFilament, type FilamentSelection } from "../state/filamentAssignment";
import { slotColours, swatchStyle } from "../state/filamentColours";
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
import { alignParts, distributeParts, type AlignType, type DistributeType } from "../state/partsOps";
import { partsSelection } from "../state/partsSelection";
import { fillBedWithCopies, fillBedWithInstances } from "../state/fillBedOps";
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
import { exportStl, stlSelectionKind } from "../state/exports";
import { instanceEdits } from "./instanceEdits";
import { addPart, addPartFiles, PRIMITIVE_SHAPES, CHANGE_TYPES, PRECISE_SEAM_TYPES, setPartType } from "../state/parts";
import { toggleObjectProcessSettings } from "../state/objectProcessScope";
import { useApp } from "../state/store";
import { chooseFiles } from "./filePicker";
import { flushChecked, flushEnabled, toggleFlushOption, type DropMenu, type FlushMenu } from "./objectMenuState";

export type MenuContext = {
  scene: Scene;
  selection: readonly FilamentSelection[];
  clipboard: ProcessSettingsClipboard | null;
  objectId: number;
  volume?: number;
  instance?: number;
  slicing: boolean;
  busy: boolean;
  objectIndex: number;
  onClose: () => void;
  onClone?: (object: number, instance?: number) => void;
  onCopies?: () => void;
  openReplace?: (object: number, volume: number) => void;
  flush: FlushMenu | null;
  drop: DropMenu;
};

export const selectedObject = (scene: Scene, objectId: number) => scene.objects.find(({ id }) => id === objectId);
export const objectIndex = (scene: Scene, objectId: number) => scene.objects.findIndex(({ id }) => id === objectId);
export const targetVolume = (object: SceneObject | undefined, volumeId?: number) =>
  volumeId === undefined ? undefined : object?.volumes.find(({ id }) => id === volumeId);

export function targetsOf(ctx: MenuContext) {
  return ctx.selection.length
    ? [...ctx.selection]
    : [{ object: ctx.objectId, volume: ctx.volume, instance: ctx.instance }];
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
      title: "Edit Process Settings",
      disabled: ctx.busy,
      run: toggleObjectProcessSettings,
    },
    {
      label: "Copy Process Settings",
      title: "Copy Process Settings",
      disabled: ctx.busy || targets.length !== 1,
      run: () => void copyProcessSettings(targets),
    },
    {
      label: "Paste Process Settings",
      title: "Paste Process Settings",
      disabled: ctx.busy || !canPaste,
      run: () => void pasteProcessSettings(targets),
    },
  ];
}

export function flushRows(ctx: MenuContext): MenuRow[] {
  const flush = ctx.flush;
  if (!flush) return [];
  const items = [
    ["flush_into_infill", "Flush into objects' infill"],
    ["flush_into_objects", "Flush into this object"],
    ["flush_into_support", "Flush into objects' support"],
  ] as const;
  return [
    {
      label: "Flush Options",
      title: "Flush Options",
      disabled: ctx.busy,
      submenu: items.map(([key, label]) => {
        const checked = flushChecked(flush, key);
        return {
          label,
          title: label,
          checked,
          disabled: ctx.busy || !flushEnabled(flush),
          run: () => void toggleFlushOption(ctx.objectIndex, key, checked),
        };
      }),
    },
  ];
}

export function filamentRows(ctx: MenuContext): MenuRow[] {
  const state = useApp.getState();
  const names = activeFilamentNames(state.presetSelection, ctx.scene);
  if (!state.plater || names.length < 2) return [];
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
  const swatches = slotColours(state.presetSelection, ctx.scene.settings ?? null, ctx.scene.filamentSlots);
  const label = targets.length === 1 ? "Change Filament" : "Set Filament for selected items";
  return [
    {
      label,
      title: label,
      disabled: ctx.busy,
      submenu: [
        ...(modifier
          ? [{ label: "Default", title: "Default", disabled: ctx.busy, run: () => void assignFilament({ targets }, 0) }]
          : []),
        ...names.map((name, index) => ({
          label: name || `Filament ${index + 1}`,
          ariaLabel: name ? `Filament ${index + 1}: ${name}` : `Filament ${index + 1}`,
          title: name || `Filament ${index + 1}`,
          disabled: ctx.busy,
          swatch: swatchStyle(swatches[index]),
          swatchText: String(index + 1),
          run: () => void assignFilament({ targets }, index + 1),
        })),
      ],
    },
  ];
}

export function instancesRows(ctx: MenuContext): MenuRow[] {
  const index = ctx.objectIndex;
  const item = ctx.scene.objects[index];
  if (index < 0 || !item) return [];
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

export function transformRows(ctx: MenuContext, showMirror = true, scalable = true): MenuRow[] {
  const index = ctx.objectIndex;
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
        disabled: ctx.busy || index < 0,
        run: () => void mirrorInstance({ object: index, instance: ctx.instance ?? 0 }, axis),
      });
  }
  if (scalable) {
    if (rows.length) rows.push("-");
    rows.push({
      label: "Scale to build volume",
      title: "Scale an object to fit the build volume",
      disabled: ctx.busy || index < 0 || targetsOf(ctx).length !== 1,
      run: () => void scaleToFit({ object: index, instance: ctx.instance ?? 0 }),
    });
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

export function modifyRows(ctx: MenuContext): MenuRow[] {
  const targets = targetsOf(ctx);
  const target = targets.length === 1 ? targets[0] : undefined;
  const split = target ? splitAvailability(ctx.scene, [target]) : null;
  const item = ctx.scene.objects[ctx.objectIndex];
  if (!item) return [];
  const rows: MenuRow[] = [];
  if (target) {
    rows.push({ heading: "Split:" });
    rows.push({
      label: "To Objects",
      title: "Split the selected object into multiple objects",
      disabled: ctx.busy || !split?.toObjects,
      run: () => split && void splitToObjects(split.object),
    });
    rows.push({
      label: "To Parts",
      title: "Split the selected object into multiple parts",
      disabled: ctx.busy || !split?.toParts,
      run: () => split && void splitToParts(split.object, split.volumeIndex),
    });
    rows.push("-");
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

export function addVolumeRows(
  objectId: number,
  instance: number,
  volumeType: PartVolumeType,
  disabled: boolean,
): MenuRow[] {
  return [
    {
      label: "Load...",
      title: "Load a part from a file",
      disabled,
      run: () =>
        chooseFiles(
          ".stl,.oltp,.obj,.amf,.drc",
          true,
          (files) => void addPartFiles(objectId, instance, volumeType, files),
        ),
    },
    "-",
    ...PRIMITIVE_SHAPES.map((shape: PrimitiveShape) => ({
      label: shape,
      title: shape,
      disabled,
      run: () => void addPart(objectId, instance, shape, volumeType),
    })),
  ];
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
        : volumes.some((v) => !v?.preciseSeam && v?.type === type);
    return {
      label,
      title: label,
      checked,
      disabled: ctx.busy || blocked,
      run: () => void setPartType(targets, type),
    };
  });
}

export function preciseSeamRows(ctx: MenuContext): MenuRow[] {
  const volumes = targetsOf(ctx).map((t) => targetVolume(selectedObject(ctx.scene, t.object), t.volume));
  if (!volumes.length || !volumes.every((v) => v?.preciseSeam !== undefined && v?.preciseSeam !== null)) return [];
  return PRECISE_SEAM_TYPES.map(({ label, type, wire }) => ({
    label,
    title: label,
    checked: volumes.some((v) => v?.preciseSeam === wire),
    disabled: ctx.busy,
    run: () => void setPartType(targetsOf(ctx), type),
  }));
}

export function moreRows(ctx: MenuContext): MenuRow[] {
  const rows: MenuRow[] = [];
  const targets = targetsOf(ctx);
  const item = ctx.scene.objects[ctx.objectIndex];
  const replaceVolume =
    targets.length === 1 && item
      ? ctx.volume !== undefined
        ? item.volumes.findIndex(({ id }) => id === ctx.volume)
        : item.volumes.length === 1
          ? 0
          : -1
      : -1;
  if (replaceVolume >= 0 && ctx.openReplace) {
    rows.push({
      label: "Replace 3D file...",
      title: "Replace the selected part with a new 3D file",
      disabled: ctx.busy,
      run: () => ctx.openReplace?.(ctx.objectIndex, replaceVolume),
    });
  }
  if (ctx.volume === undefined) {
    const kind = stlSelectionKind(ctx.scene, targets);
    if (targets.length <= 1) {
      rows.push({
        label: "Export as one STL...",
        title: "Export as one STL",
        disabled: ctx.busy || kind !== "single",
        run: () => void exportStl(targets, false),
      });
    } else if (targets.every((t) => t.volume === undefined)) {
      rows.push({
        label: "Export as one STL...",
        title: "Export as one STL",
        disabled: ctx.busy || kind !== "multiple",
        run: () => void exportStl(targets, false),
      });
      rows.push({
        label: "Export as STLs...",
        title: "Export as STLs",
        disabled: ctx.busy || kind !== "multiple",
        run: () => void exportStl(targets, true),
      });
    }
  }
  return rows;
}

export function chooseReplacementFile(object: number, volume: number, onClose: () => void) {
  chooseFiles(".stl,.oltp,.obj,.amf,.drc,.3mf,.step,.stp,.scad,.zip", false, ([file]) => {
    if (!file) return;
    onClose();
    void replace3dFile(object, volume, file);
  });
}
