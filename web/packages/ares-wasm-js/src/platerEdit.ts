import type { DeleteVolumeRefusal, DeleteVolumeResult } from "./clipboardProtocol.js";
import type { PlaterEdit, RequestBody, WorkerRequest } from "./protocol.js";
export type { DeleteVolumeRefusal, DeleteVolumeResult, VolumeKey } from "./clipboardProtocol.js";
import type { PlaterClipboard, PlaterSession, PlaterSnapshot } from "./wasm/ares_wasm.js";
import { dropPlateViewer, dropPlateViewers } from "./workerViewer.js";

/** Applies one `platerEdit` request to its session. */
export function applyEdit(session: PlaterSession, edit: PlaterEdit, clipboard: PlaterClipboard) {
  switch (edit.op) {
    case "autoOrient":
      return session.autoOrient(edit.selectedObject, edit.currentPlate);
    case "translate":
      return session.translate(edit.object, edit.instance, new Float64Array(edit.displacement), edit.coordinates);
    case "setPosition":
      return session.setPosition(
        edit.object,
        edit.instance,
        JSON.stringify({ axis: edit.axis, value: edit.value }),
        edit.coordinates,
      );
    case "rotate":
      return session.rotate(edit.object, edit.instance, new Float64Array(edit.radians));
    case "layOnFace":
      return session.layOnFace(edit.object, edit.instance, new Float64Array(edit.normal));
    case "cut": {
      const { object, instance, plane, result } = edit;
      const frame = typeof plane === "number" ? undefined : plane;
      const z = typeof plane === "number" ? plane : Number.NaN;
      return session.cut(object, instance, z, JSON.stringify({ ...result, plane: frame }));
    }
    case "cutByContour": {
      const { object, instance, plane, selected, placement, keepUpper, keepLower, keepPaint } = edit;
      return session.cutByContour(
        object,
        instance,
        JSON.stringify({ plane, selected, placement, keepUpper, keepLower, keepPaint }),
      );
    }
    case "setAbsoluteRotation":
      return session.setAbsoluteRotation(edit.object, edit.instance, edit.axis, edit.degrees);
    case "setScale":
      return session.setScale(edit.object, edit.instance, JSON.stringify(edit.edit), edit.coordinates);
    case "setSize":
      return session.setSize(edit.object, edit.instance, JSON.stringify(edit.edit), edit.coordinates);
    case "scale":
      return session.scale(edit.object, edit.instance, new Float64Array(edit.factor), edit.coordinates);
    case "transformSelection":
      return session.transformSelection(edit.mode, Uint32Array.from(edit.keys), JSON.stringify(edit.operation));
    case "measureScale":
      return session.measureScale(edit.ratio);
    case "assembleAction":
      return session.assembleAction(edit.action, edit.value);
    case "assembleSetXyz":
      return session.assembleSetXyz(edit.axis, edit.value);
    case "mirror":
      return session.mirror(edit.object, edit.instance, edit.axis);
    case "scaleToFit":
      return session.scaleToFit(edit.object, edit.instance);
    case "setFilament":
      return session.setFilament(JSON.stringify(edit.targets), edit.slot, edit.count);
    case "setObjectSupport":
      return session.setObjectSupport(edit.object, edit.enabled);
    case "setObjectOption":
      return session.setObjectOption(edit.object, edit.key, edit.value);
    case "resetObjectOptions":
      return session.resetObjectOptions(edit.object);
    case "setVolumeOption":
      return session.setVolumeOption(edit.object, edit.volume, edit.key, edit.value);
    case "resetVolumeOptions":
      return session.resetVolumeOptions(edit.object, edit.volume);
    case "layersEditing":
      return session.layersEditing(edit.object);
    case "editLayerRangeBounds":
      return session.editLayerRangeBounds(
        edit.object,
        JSON.stringify([edit.oldMin, edit.oldMax]),
        JSON.stringify([edit.newMin, edit.newMax]),
      );
    case "addLayerRangeAfterCurrent":
      return session.addLayerRangeAfterCurrent(edit.object, edit.minZ, edit.maxZ);
    case "deleteLayerRange":
      return session.deleteLayerRange(edit.object, edit.minZ, edit.maxZ);
    case "deleteAllLayerRanges":
      return session.deleteAllLayerRanges(edit.object);
    case "setLayerRangeOption":
      return session.setLayerRangeOption(edit.object, JSON.stringify([edit.minZ, edit.maxZ]), edit.key, edit.value);
    case "resetLayerRangeOptions":
      return session.resetLayerRangeOptions(edit.object, edit.minZ, edit.maxZ);
    case "copyLayerRanges":
      return session.copyLayerRanges(edit.object, edit.ranges === undefined ? undefined : JSON.stringify(edit.ranges));
    case "pasteLayerRanges":
      return session.pasteLayerRanges(edit.object);
    case "setFilamentCell":
      return session.setFilamentCell(JSON.stringify(edit.target), edit.slot, edit.count);
    case "remapFilaments":
      return session.remapFilaments(edit.object, new Int32Array(edit.targets));
    case "beginPaintTool":
      return session.beginPaintTool(edit.object, edit.channel, edit.slot);
    case "releasePaint":
      return session.releasePaint(edit.object, edit.channel, edit.slot);
    case "closePaintTool":
      return session.closePaintTool(edit.object, edit.channel, edit.slot);
    case "gapFill":
      return session.gapFill(edit.object, edit.channel, edit.gapArea);
    case "erasePaint":
      return session.erasePaint(edit.object, edit.channel);
    case "addTextureLayer":
      return session.addTextureLayer(edit.object, edit.texture?.name, edit.texture?.path, edit.texture?.imageData);
    case "setTextureLayerTexture":
      return session.setTextureLayerTexture(
        edit.object,
        edit.slot,
        JSON.stringify({ name: edit.name, path: edit.path }),
        edit.imageData,
      );
    case "importCustomTexture":
      return session.importCustomTexture(
        edit.object,
        edit.slot,
        JSON.stringify({ name: edit.name, path: edit.path }),
        edit.imageData,
      );
    case "removeTextureLayer":
      return session.removeTextureLayer(edit.object, edit.slot);
    case "moveTextureLayer":
      return session.moveTextureLayer(edit.object, edit.slot, edit.toIndex);
    case "setTextureLayerSettings":
      return session.setTextureLayerSettings(edit.object, JSON.stringify(edit.layer));
    case "captureTextureViewProjection":
      return session.captureTextureViewProjection(
        edit.object,
        edit.slot,
        JSON.stringify({
          instance: edit.instance,
          right: edit.right,
          up: edit.up,
          setMethod: edit.setMethod,
        }),
      );
    case "selectTextureVisibleFaces":
      return session.selectTextureVisibleFaces(
        edit.object,
        edit.slot,
        JSON.stringify({
          instance: edit.instance,
          eye: edit.eye,
          forward: edit.forward,
          ortho: edit.ortho,
        }),
      );
    case "setTextureOptions":
      return session.setTextureOptions(edit.object, JSON.stringify(edit.options));
    case "selectWholeModelTexture":
      return session.selectWholeModelTexture(edit.object, edit.slot);
    case "eraseWholeModelTexture":
      return session.eraseWholeModelTexture(edit.object, edit.slot);
    case "editFilamentSlots":
      return session.editFilamentSlots(JSON.stringify(edit.edit));
    case "addPlate":
      return session.addPlate();
    case "duplicatePlate":
      return session.duplicatePlate();
    case "renameObject":
      return session.renameObject(edit.object, edit.name);
    case "renamePart":
      return session.renamePart(edit.object, edit.volume, edit.name);
    case "renamePlate":
      return session.renamePlate(edit.plate, edit.name);
    case "orderObjects":
      return session.orderObjects(edit.order, edit.allPlates);
    case "moveObject":
      return session.moveObject(edit.from, edit.to);
    case "moveVolume":
      return session.moveVolume(edit.object, edit.from, edit.to);
    case "invalidateCut":
      return session.invalidateCut(edit.object);
    case "deleteAllConnectors":
      return session.deleteAllConnectors(edit.object);
    case "splitInstances":
      return session.splitInstances(edit.object, Uint32Array.from(edit.instances));
    case "deletePlate":
      return session.deletePlate(edit.index);
    case "movePlate":
      return session.movePlate(edit.index);
    case "setPlateImexMode":
      return session.setPlateImexMode(edit.plate, edit.mode);
    case "setPlateImexHeadFilamentMap":
      return session.setPlateImexHeadFilamentMap(edit.plate, JSON.stringify(edit.map));
    case "lockPlate":
      return session.lockPlate(edit.index, edit.locked);
    case "setPlateTicks":
      return session.setPlateTicks(edit.plate, JSON.stringify(edit.ticks));
    case "selectPlate":
      return session.selectPlate(edit.index);
    case "increaseInstances":
      return session.increaseInstances(edit.object, edit.num);
    case "decreaseInstances":
      return session.decreaseInstances(edit.object, edit.num);
    case "deleteObject":
      return session.deleteObject(edit.object);
    case "smoothMesh":
      return session.smoothMesh(edit.object, edit.volume ?? undefined, edit.keepPainting);
    case "splitToObjects":
      return session.splitToObjects(edit.object, edit.keepZ, edit.keepPainting ?? false);
    case "splitToParts":
      return session.splitToParts(edit.object, edit.volume, edit.keepPainting ?? false);
    case "addPrimitive":
      return session.addPrimitive(edit.shape, JSON.stringify(edit.size), edit.selectionActive);
    case "checkPrimitiveSize":
      return session.checkPrimitiveSize(edit.shape, JSON.stringify(edit.size));
    case "addPart":
      return session.addPart(
        edit.object,
        edit.instance,
        edit.shape,
        JSON.stringify({ size: edit.size, volumeType: edit.volumeType }),
      );
    case "centerObject":
      return session.centerObject(edit.object);
    case "centerObjects":
      return session.centerObjects(Uint32Array.from(edit.objects));
    case "align":
      return "instances" in edit
        ? session.alignInstances(
            JSON.stringify(edit.instances),
            alignTypeCode(edit.alignType),
            alignParentCode(edit.parent),
            edit.coordinates,
          )
        : session.align(Uint32Array.from(edit.objects), alignTypeCode(edit.alignType), alignParentCode(edit.parent));
    case "distribute":
      return "instances" in edit
        ? session.distributeInstances(
            JSON.stringify(edit.instances),
            distributeTypeCode(edit.distributeType),
            edit.coordinates,
          )
        : session.distribute(Uint32Array.from(edit.objects), distributeTypeCode(edit.distributeType));
    case "alignParts":
      return session.alignParts(
        edit.object,
        edit.instance,
        JSON.stringify({
          volumes: edit.volumes,
          mode: partsModeCode(edit.mode),
          alignType: alignTypeCode(edit.alignType),
          parent: alignParentCode(edit.parent),
          coordinates: edit.coordinates,
        }),
      );
    case "distributeParts":
      return session.distributeParts(
        edit.object,
        edit.instance,
        JSON.stringify({
          volumes: edit.volumes,
          mode: partsModeCode(edit.mode),
          distributeType: distributeTypeCode(edit.distributeType),
          coordinates: edit.coordinates,
        }),
      );
    case "fillBedWithCopies":
      return session.fillBedWithCopies(edit.object, edit.instance, JSON.stringify(edit.settings));
    case "fillBedWithInstances":
      return session.fillBedWithInstances(edit.object, edit.instance, JSON.stringify(edit.settings));
    case "dropObjects":
      return session.dropObjects(Uint32Array.from(edit.selection.flat()));
    case "dropParts":
      return session.dropParts(Uint32Array.from(edit.parts.flat()));
    case "togglePrintable":
      return session.togglePrintable(edit.object, edit.instance);
    case "setPrintable":
      return session.setPrintable(Uint32Array.from(edit.objects), edit.value);
    case "toggleAutoDrop":
      return session.toggleAutoDrop(Uint32Array.from(edit.objects));
    case "setAutoDrop":
      return session.setAutoDrop(Uint32Array.from(edit.objects), edit.value);
    case "copySelection":
      return session.copySelection(Uint32Array.from(edit.selection.flat()), clipboard);
    case "cutSelection":
      return session.cutSelection(Uint32Array.from(edit.selection.flat()), clipboard);
    case "deleteSelection":
      return session.deleteSelection(Uint32Array.from(edit.selection.flat()));
    case "deleteVolumeRows":
      return session.deleteVolumeRows(edit.object, Uint32Array.from(edit.volumeIds));
    case "assemble":
      return session.assemble(Uint32Array.from(edit.objects), Uint32Array.from(edit.instances.flat()));
    case "pasteClipboard":
      return session.pasteClipboard(clipboard);
    case "cloneObjects":
      return session.cloneObjects(
        Uint32Array.from(edit.selection.flat()),
        edit.count,
        edit.arrange ? JSON.stringify(edit.settings) : undefined,
        clipboard,
      );
    case "deleteInstance":
      return session.deleteInstance(edit.object, edit.instance);
    case "deleteAllObjects":
      return session.deleteAllObjects();
    case "deletePlateObjects":
      return session.deletePlateObjects();
    case "setNumberOfCopies":
      return session.setNumberOfCopies(edit.object, edit.num);
    case "arrange":
      return session.arrange(edit.plate, JSON.stringify(edit.settings));
    case "registerTextFont":
      return session.registerTextFont(edit.path, edit.data);
    case "addTextObject":
      return session.addTextObject(JSON.stringify(edit.settings), edit.bed?.[0], edit.bed?.[1]);
    case "addTextVolume":
      return session.addTextVolume(edit.object, edit.volumeType, JSON.stringify(edit.settings), edit.transform);
    case "updateTextVolume":
      return session.updateTextVolume(edit.object, edit.volume, JSON.stringify(edit.settings));
    case "setTextVolumeFromSurface":
      return session.setTextVolumeFromSurface(
        edit.object,
        edit.volume,
        edit.distance ?? undefined,
        edit.previous ?? undefined,
      );
    case "setTextVolumeType":
      return session.setTextVolumeType(edit.object, edit.volume, edit.volumeType);
    case "closeTextVolume":
      return session.closeTextVolume(edit.object, edit.volume, edit.text);
    case "addSvgObject":
      return session.addSvgObject(edit.data, edit.path, edit.bed?.[0], edit.bed?.[1]);
    case "addSvgVolume":
      return session.addSvgVolume(edit.object, edit.volumeType, edit.data, edit.path);
    case "updateSvgVolume":
      return session.updateSvgVolume(edit.object, edit.volume, JSON.stringify(edit.update));
    case "changeSvgFile":
      return session.changeSvgFile(edit.object, edit.volume, edit.data, edit.path);
    case "saveSvgAs":
      return session.saveSvgAs(edit.object, edit.volume, edit.path);
    case "forgetSvgPath":
      return session.forgetSvgPath(edit.object, edit.volume);
    case "bakeSvgVolume":
      return session.bakeSvgVolume(edit.object, edit.volume);
    case "mirrorSvgVolume":
      return session.mirrorSvgVolume(edit.object, edit.volume, edit.axis);
    case "setSvgVolumeFromSurface":
      return session.setSvgVolumeFromSurface(
        edit.object,
        edit.volume,
        edit.distance ?? undefined,
        edit.previous ?? undefined,
      );
    case "setSvgVolumeType":
      return session.setSvgVolumeType(edit.object, edit.volume, edit.volumeType);
  }
}

type SnapshotRequest = Extract<
  WorkerRequest,
  { kind: "platerTakeSnapshot" | "platerLoadSnapshot" | "platerDropSnapshots" }
>;

/** Undo/redo snapshots of each plater session by id (`UndoRedo::Stack`). */
const snapshots = new Map<number, Map<number, PlaterSnapshot>>();

/** Returns the open `PlaterSession` handle for `sessionId`. */
export function sessionFor(sessionId: number, sessions: Map<number, PlaterSession>): PlaterSession {
  const session = sessions.get(sessionId);
  if (!session) throw new Error("Plater session is closed");
  return session;
}

/** Applies one snapshot request to its session: take one, load one back, or drop the ones it names. */
export function handlePlaterSnapshots(
  request: SnapshotRequest,
  sessions: Map<number, PlaterSession>,
): [unknown, Transferable[]] {
  const { sessionId } = request;
  switch (request.kind) {
    case "platerTakeSnapshot": {
      const session = sessionFor(sessionId, sessions);
      const taken = snapshots.get(sessionId) ?? new Map<number, PlaterSnapshot>();
      taken.get(request.snapshotId)?.free();
      taken.set(request.snapshotId, session.takeSnapshot());
      snapshots.set(sessionId, taken);
      return [undefined, []];
    }
    case "platerLoadSnapshot": {
      const session = sessionFor(sessionId, sessions);
      const snapshot = snapshots.get(sessionId)?.get(request.snapshotId);
      if (!snapshot) throw new Error("Plater snapshot is closed");
      session.loadSnapshot(snapshot);
      dropPlateViewers(sessionId);
      return [JSON.parse(session.layout()), []];
    }
    case "platerDropSnapshots": {
      const taken = snapshots.get(sessionId);
      if (!taken) return [undefined, []];
      for (const snapshotId of request.snapshotIds) {
        taken.get(snapshotId)?.free();
        taken.delete(snapshotId);
      }
      return [undefined, []];
    }
  }
}

/** Frees the snapshots a released session holds. */
export function freeSnapshots(sessionId: number) {
  for (const snapshot of snapshots.get(sessionId)?.values() ?? []) snapshot.free();
  snapshots.delete(sessionId);
}

/** The WASM align binding's type code: 0 = front (`AlignType::Y_MIN`), 1 = back (`AlignType::Y_MAX`), 2 = left (`AlignType::X_MIN`), 3 = right (`AlignType::X_MAX`), 4 = left-right center (`AlignType::CENTER_X`), 5 = front-back center (`AlignType::CENTER_Y`), 6 = bottom (`AlignType::Z_MIN`), 7 = top (`AlignType::Z_MAX`), 8 = top-bottom center (`AlignType::CENTER_Z`). */
function alignTypeCode(
  alignType: "front" | "back" | "left" | "right" | "centerX" | "centerY" | "bottom" | "centerZ" | "top",
): 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 {
  switch (alignType) {
    case "front":
      return 0;
    case "back":
      return 1;
    case "left":
      return 2;
    case "right":
      return 3;
    case "centerX":
      return 4;
    case "centerY":
      return 5;
    case "bottom":
      return 6;
    case "top":
      return 7;
    case "centerZ":
      return 8;
  }
}

/** The WASM align binding's parent code: 0 = the selection, 1 = the holding plate (`align_parent`). */
function alignParentCode(parent: "selection" | "plate"): 0 | 1 {
  return parent === "plate" ? 1 : 0;
}

/** The WASM parts bindings' mode code: 0 = instance selection, 1 = volume selection. */
function partsModeCode(mode: "instance" | "volume"): 0 | 1 {
  return mode === "volume" ? 1 : 0;
}

/** The WASM distribute binding's type code: 0 = left-right (`AlignType::DISTRIBUTE_X`), 1 = front-back (`AlignType::DISTRIBUTE_Y`), 2 = top-bottom (`AlignType::DISTRIBUTE_Z`). */
function distributeTypeCode(distributeType: "x" | "y" | "z"): 0 | 1 | 2 {
  switch (distributeType) {
    case "x":
      return 0;
    case "y":
      return 1;
    case "z":
      return 2;
  }
}

/** Applies one `platerEdit` request to its session and returns the new layout. */
export function handlePlaterEdit(
  request: Extract<WorkerRequest, { kind: "platerEdit" }>,
  sessions: Map<number, PlaterSession>,
  clipboard: () => PlaterClipboard,
): [unknown, Transferable[]] {
  const session = sessionFor(request.sessionId, sessions);
  if (request.globalOverrides) session.setGlobalProcessOverrides(JSON.stringify(request.globalOverrides));
  const result = applyEdit(session, request.edit, clipboard());
  // A tick change invalidates its own plate's slice alone for ToolChange/Custom/Template/Pause
  // (Plater.cpp:8205-8210). ColorChange/Unknown, plate switches and selection copies keep slices
  // (PartPlate.cpp:4761, Plater.cpp:18185-18189).
  if (request.edit.op === "setPlateTicks") {
    const kind = request.edit.eventType;
    if (
      kind === undefined ||
      kind === "ToolChange" ||
      kind === "Custom" ||
      kind === "Template" ||
      kind === "PausePrint"
    )
      dropPlateViewer(request.sessionId, request.edit.plate + 1, true);
  } else if (request.edit.op === "setPlateImexMode" || request.edit.op === "setPlateImexHeadFilamentMap") {
    dropPlateViewer(request.sessionId, request.edit.plate + 1, true);
  } else if (
    request.edit.op !== "copySelection" &&
    request.edit.op !== "copyLayerRanges" &&
    request.edit.op !== "selectPlate"
  )
    dropPlateViewers(request.sessionId);
  if (request.edit.op === "smoothMesh")
    return [{ layout: JSON.parse(session.layout()), notice: result as string | null }, []];
  if (request.edit.op === "deleteSelection" || request.edit.op === "deleteVolumeRows") {
    return [
      {
        layout: JSON.parse(session.layout()),
        refusals: JSON.parse(result as string) as DeleteVolumeRefusal[],
      } satisfies DeleteVolumeResult,
      [],
    ];
  }
  return [JSON.parse(session.layout()), []];
}

function handlePlaterPrimitive(
  request: Extract<RequestBody, { kind: "platerPrimitiveSizeFields" | "platerSetPartType" }>,
  sessions: Map<number, PlaterSession>,
): [unknown, Transferable[]] {
  const active = sessionFor(request.sessionId, sessions);
  if (request.kind === "platerPrimitiveSizeFields") return [JSON.parse(active.primitiveSizeFields(request.shape)), []];
  if (request.check) return [active.checkPartType(JSON.stringify(request.selection), request.target), []];
  const changed = active.setPartType(JSON.stringify(request.selection), request.target);
  if (changed) dropPlateViewers(request.sessionId);
  return [{ changed, layout: JSON.parse(active.layout()) }, []];
}

function handlePlaterArrangeSettings(
  request: Extract<RequestBody, { kind: "platerArrangeSettings" | "platerShownArrangeSettings" }>,
  sessions: Map<number, PlaterSession>,
): [unknown, Transferable[]] {
  const active = sessionFor(request.sessionId, sessions);
  if (request.kind === "platerShownArrangeSettings")
    return [JSON.parse(active.shownArrangeSettings(JSON.stringify(request.settings))), []];
  return [
    {
      defaults: JSON.parse(active.defaultArrangeSettings()),
      key: active.arrangeSettingsKey(),
      showsCalibrationRegion: active.showsCalibrationRegion(),
    },
    [],
  ];
}

type MiscRequest = Extract<
  WorkerRequest,
  {
    kind:
      | "platerPrimitiveSizeFields"
      | "platerSetPartType"
      | "platerArrangeSettings"
      | "platerShownArrangeSettings"
      | "platerTakeSnapshot"
      | "platerLoadSnapshot"
      | "platerDropSnapshots";
  }
>;

/** Primitive add/change-type, arrange settings and undo snapshot requests. */
export function handlePlaterMisc(
  request: MiscRequest,
  sessions: Map<number, PlaterSession>,
): [unknown, Transferable[]] {
  if (request.kind === "platerPrimitiveSizeFields" || request.kind === "platerSetPartType")
    return handlePlaterPrimitive(request, sessions);
  if (request.kind === "platerArrangeSettings" || request.kind === "platerShownArrangeSettings")
    return handlePlaterArrangeSettings(request, sessions);
  return handlePlaterSnapshots(request, sessions);
}

/** Reads a text volume's stored settings; null for a non-text volume. */
export function handleTextVolumeSettings(
  request: Extract<WorkerRequest, { kind: "platerTextVolumeSettings" }>,
  sessions: Map<number, PlaterSession>,
): [unknown, Transferable[]] {
  const raw = sessionFor(request.sessionId, sessions).textVolumeSettings(request.object, request.volume);
  return [raw === undefined || raw === null ? null : JSON.parse(raw), []];
}

/** Font name-table metadata of a registered font face (serialized JSON). */
export function handleTextFontMetadata(
  request: Extract<WorkerRequest, { kind: "platerTextFontMetadata" }>,
  sessions: Map<number, PlaterSession>,
): [unknown, Transferable[]] {
  const raw = sessionFor(request.sessionId, sessions).textFontMetadata(request.path, request.collection);
  return [JSON.parse(raw), []];
}

/** Reads an SVG volume's stored settings; null for a non-SVG volume. */
export function handleSvgVolumeSettings(
  request: Extract<WorkerRequest, { kind: "platerSvgVolumeSettings" }>,
  sessions: Map<number, PlaterSession>,
): [unknown, Transferable[]] {
  const raw = sessionFor(request.sessionId, sessions).svgVolumeSettings(request.object, request.volume);
  return [raw === undefined || raw === null ? null : JSON.parse(raw), []];
}

/** Current SVG bytes of an SVG volume (empty for a non-SVG volume). */
export function handleSvgVolumeFile(
  request: Extract<WorkerRequest, { kind: "platerSvgVolumeFile" }>,
  sessions: Map<number, PlaterSession>,
): [unknown, Transferable[]] {
  const data = sessionFor(request.sessionId, sessions).svgVolumeFile(request.object, request.volume);
  return [data, [data.buffer]];
}

/** Characters of `text` missing from the registered face. */
export function handleTextMissingGlyphs(
  request: Extract<WorkerRequest, { kind: "platerTextMissingGlyphs" }>,
  sessions: Map<number, PlaterSession>,
): [unknown, Transferable[]] {
  return [
    sessionFor(request.sessionId, sessions).textFontMissingGlyphs(request.path, request.collection, request.text),
    [],
  ];
}
