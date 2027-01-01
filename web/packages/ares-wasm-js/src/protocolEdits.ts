import type { FilamentSlotEdit } from "./filamentSlots.js";
import type { ClipboardEdit } from "./clipboardProtocol.js";
import type { CutEdit } from "./cutProtocol.js";
import type { DropEdit } from "./dropProtocol.js";
import type { PlateTicks, TickType } from "./layerTicks.js";
import type { ArrangeSettings, CoordinateType, FilamentTarget, InstanceKey, PaintChannel, ScaleEdit } from "./types.js";
import type { PlaterAlignEdit } from "./alignProtocol.js";
import type { MeasureEdit } from "./measureProtocol.js";
import type { PrimitiveEdit } from "./primitiveProtocol.js";
import type { LayerRangesEdit } from "./layerRangesProtocol.js";
import type { PaintToolChannel, TextureLayerJson, TextureOptionsJson } from "./textureDisplacementProtocol.js";

type Vec3 = [number, number, number];

/** One plater session edit; `object` and `instance` index `Scene.objects` and its `instances`. */
export type PlaterEdit =
  | { op: "autoOrient"; selectedObject: number | null; currentPlate: number | null }
  | { op: "translate"; object: number; instance: number; displacement: Vec3; coordinates: CoordinateType }
  | { op: "setPosition"; object: number; instance: number; axis: 0 | 1 | 2; value: number; coordinates: CoordinateType }
  | { op: "rotate"; object: number; instance: number; radians: Vec3 }
  | { op: "layOnFace"; object: number; instance: number; normal: Vec3 }
  | CutEdit
  | { op: "setAbsoluteRotation"; object: number; instance: number; axis: 0 | 1 | 2; degrees: number }
  | { op: "setScale" | "setSize"; object: number; instance: number; edit: ScaleEdit; coordinates: CoordinateType }
  | { op: "scale"; object: number; instance: number; factor: Vec3; coordinates: CoordinateType }
  | { op: "mirror"; object: number; instance: number; axis: 0 | 1 | 2 }
  | { op: "scaleToFit"; object: number; instance: number }
  | MeasureEdit
  | { op: "setFilament"; targets: readonly FilamentTarget[]; slot: number; count: number }
  | { op: "setObjectSupport"; object: number; enabled: boolean | undefined }
  | { op: "setObjectOption"; object: number; key: string; value: string | undefined }
  | { op: "resetObjectOptions"; object: number }
  | { op: "setVolumeOption"; object: number; volume: number; key: string; value: string | undefined }
  | { op: "resetVolumeOptions"; object: number; volume: number }
  | LayerRangesEdit
  | { op: "setFilamentCell"; target: FilamentTarget; slot: number; count: number }
  | { op: "remapFilaments"; object: number; targets: readonly number[] }
  | { op: "beginPaintTool"; object: number; channel: PaintToolChannel; slot?: number }
  | { op: "releasePaint"; object: number; channel: PaintToolChannel; slot?: number }
  | { op: "closePaintTool"; object: number; channel: PaintToolChannel; slot?: number }
  | { op: "gapFill"; object: number; channel: PaintChannel; gapArea: number }
  | { op: "erasePaint"; object: number; channel: PaintChannel }
  | {
      op: "addTextureLayer";
      object: number;
      texture?: { name: string; path: string; imageData: Uint8Array };
    }
  | {
      op: "setTextureLayerTexture" | "importCustomTexture";
      object: number;
      slot: number;
      name: string;
      path: string;
      imageData: Uint8Array;
    }
  | { op: "removeTextureLayer"; object: number; slot: number }
  | { op: "moveTextureLayer"; object: number; slot: number; toIndex: number }
  | { op: "setTextureLayerSettings"; object: number; layer: TextureLayerJson }
  | {
      op: "captureTextureViewProjection";
      object: number;
      instance: number;
      slot: number;
      right: [number, number, number];
      up: [number, number, number];
      setMethod: boolean;
    }
  | { op: "setTextureOptions"; object: number; options: TextureOptionsJson }
  | {
      op: "selectTextureVisibleFaces";
      object: number;
      instance: number;
      slot: number;
      eye: [number, number, number];
      forward: [number, number, number];
      ortho: boolean;
    }
  | { op: "selectWholeModelTexture" | "eraseWholeModelTexture"; object: number; slot: number }
  | { op: "editFilamentSlots"; edit: FilamentSlotEdit }
  | { op: "addPlate" }
  | { op: "duplicatePlate" }
  | { op: "renameObject"; object: number; name: string }
  | { op: "renamePart"; object: number; volume: number; name: string }
  | { op: "renamePlate"; plate: number; name: string }
  | { op: "orderObjects"; order: "name" | "filament" | "height" | "size"; allPlates: boolean }
  | { op: "invalidateCut"; object: number }
  | { op: "deletePlate"; index: number }
  | { op: "lockPlate"; index: number; locked: boolean }
  | { op: "setPlateTicks"; plate: number; ticks: PlateTicks; eventType?: TickType }
  | { op: "selectPlate"; index: number }
  | { op: "increaseInstances" | "decreaseInstances"; object: number; num: number }
  | { op: "deleteObject"; object: number }
  | { op: "splitToObjects"; object: number; keepZ: boolean; keepPainting?: boolean }
  | { op: "splitToParts"; object: number; volume: number; keepPainting?: boolean }
  | PrimitiveEdit
  | { op: "centerObject"; object: number }
  | { op: "centerObjects"; objects: readonly number[] }
  | PlaterAlignEdit
  | { op: "fillBedWithCopies" | "fillBedWithInstances"; object: number; instance: number; settings: ArrangeSettings }
  | DropEdit
  | { op: "togglePrintable"; object: number; instance: number | undefined }
  | { op: "setPrintable"; objects: readonly number[]; value: boolean }
  | { op: "toggleAutoDrop"; objects: readonly number[] }
  | { op: "setAutoDrop"; objects: readonly number[]; value: boolean }
  | ClipboardEdit
  | { op: "assemble"; objects: readonly number[]; instances: readonly InstanceKey[] }
  | { op: "deleteInstance"; object: number; instance: number }
  | { op: "deleteAllObjects" }
  | { op: "deletePlateObjects" }
  | { op: "setNumberOfCopies"; object: number; num: number }
  | { op: "arrange"; plate: number | undefined; settings: ArrangeSettings };
