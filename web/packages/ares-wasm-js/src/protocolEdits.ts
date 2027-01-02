import type { FilamentSlotEdit } from "./filamentSlots.js";
import type { ClipboardEdit } from "./clipboardProtocol.js";
import type { CutEdit } from "./cutProtocol.js";
import type { CutPlacement, CutPlane } from "./types.js";
import type { DropEdit } from "./dropProtocol.js";
import type { PlateTicks, TickType } from "./layerTicks.js";
import type {
  ArrangeSettings,
  CoordinateType,
  FilamentTarget,
  InstanceKey,
  PaintChannel,
  ScaleEdit,
  SelectionMode,
  SelectionTransformOperation,
} from "./types.js";
import type { PlaterAlignEdit } from "./alignProtocol.js";
import type { MeasureEdit } from "./measureProtocol.js";
import type { PrimitiveEdit } from "./primitiveProtocol.js";
import type { LayerRangesEdit } from "./layerRangesProtocol.js";
import type { TextVolumeSettings, TextVolumeType } from "./textVolume.js";
import type { SvgMirrorAxis, SvgVolumeType, SvgVolumeUpdate } from "./svgVolume.js";
import type { PaintToolChannel, TextureLayerJson, TextureOptionsJson } from "./textureDisplacementProtocol.js";

type Vec3 = [number, number, number];

/** One plater session edit; `object` and `instance` index `Scene.objects` and its `instances`. */
export type PlaterEdit =
  | {
      op: "autoOrient";
      selectedObject: number | null;
      currentPlate: number | null;
    }
  | {
      op: "translate";
      object: number;
      instance: number;
      displacement: Vec3;
      coordinates: CoordinateType;
    }
  | {
      op: "setPosition";
      object: number;
      instance: number;
      axis: 0 | 1 | 2;
      value: number;
      coordinates: CoordinateType;
    }
  | { op: "rotate"; object: number; instance: number; radians: Vec3 }
  | { op: "layOnFace"; object: number; instance: number; normal: Vec3 }
  | CutEdit
  | {
      op: "cutByContour";
      object: number;
      instance: number;
      plane: CutPlane;
      selected: boolean[];
      placement?: CutPlacement;
      keepUpper?: boolean;
      keepLower?: boolean;
      keepPaint?: boolean;
    }
  | { op: "setAbsoluteRotation"; object: number; instance: number; axis: 0 | 1 | 2; degrees: number }
  | { op: "setScale" | "setSize"; object: number; instance: number; edit: ScaleEdit; coordinates: CoordinateType }
  | { op: "scale"; object: number; instance: number; factor: Vec3; coordinates: CoordinateType }
  | {
      op: "transformSelection";
      mode: SelectionMode;
      keys: readonly number[];
      operation: SelectionTransformOperation;
    }
  | { op: "mirror"; object: number; instance: number; axis: 0 | 1 | 2 }
  | { op: "scaleToFit"; object: number; instance: number }
  | MeasureEdit
  | {
      op: "setFilament";
      targets: readonly FilamentTarget[];
      slot: number;
      count: number;
    }
  | { op: "setObjectSupport"; object: number; enabled: boolean | undefined }
  | {
      op: "setObjectOption";
      object: number;
      key: string;
      value: string | undefined;
    }
  | { op: "resetObjectOptions"; object: number }
  | {
      op: "setVolumeOption";
      object: number;
      volume: number;
      key: string;
      value: string | undefined;
    }
  | { op: "resetVolumeOptions"; object: number; volume: number }
  | LayerRangesEdit
  | {
      op: "setFilamentCell";
      target: FilamentTarget;
      slot: number;
      count: number;
    }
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
  | {
      op: "orderObjects";
      order: "name" | "filament" | "height" | "size";
      allPlates: boolean;
    }
  | { op: "moveObject"; from: number; to: number }
  | { op: "moveVolume"; object: number; from: number; to: number }
  | { op: "invalidateCut"; object: number }
  | { op: "deleteAllConnectors"; object: number }
  | { op: "splitInstances"; object: number; instances: readonly number[] }
  | { op: "deletePlate"; index: number }
  | { op: "movePlate"; index: number }
  | { op: "setPlateImexMode"; plate: number; mode: string }
  | { op: "setPlateImexHeadFilamentMap"; plate: number; map: Record<string, number> }
  | { op: "lockPlate"; index: number; locked: boolean }
  | {
      op: "setPlateTicks";
      plate: number;
      ticks: PlateTicks;
      eventType?: TickType;
    }
  | { op: "selectPlate"; index: number }
  | {
      op: "increaseInstances" | "decreaseInstances";
      object: number;
      num: number;
    }
  | { op: "deleteObject"; object: number }
  | { op: "smoothMesh"; object: number; volume?: number | null; keepPainting: boolean }
  | {
      op: "splitToObjects";
      object: number;
      keepZ: boolean;
      keepPainting?: boolean;
    }
  | {
      op: "splitToParts";
      object: number;
      volume: number;
      keepPainting?: boolean;
    }
  | PrimitiveEdit
  | { op: "centerObject"; object: number }
  | { op: "centerObjects"; objects: readonly number[] }
  | PlaterAlignEdit
  | {
      op: "fillBedWithCopies" | "fillBedWithInstances";
      object: number;
      instance: number;
      settings: ArrangeSettings;
    }
  | DropEdit
  | { op: "togglePrintable"; object: number; instance: number | undefined }
  | { op: "setPrintable"; objects: readonly number[]; value: boolean }
  | { op: "toggleAutoDrop"; objects: readonly number[] }
  | { op: "setAutoDrop"; objects: readonly number[]; value: boolean }
  | ClipboardEdit
  | {
      op: "assemble";
      objects: readonly number[];
      instances: readonly InstanceKey[];
    }
  | { op: "deleteInstance"; object: number; instance: number }
  | { op: "deleteAllObjects" }
  | { op: "deletePlateObjects" }
  | { op: "setNumberOfCopies"; object: number; num: number }
  | { op: "arrange"; plate: number | undefined; settings: ArrangeSettings }
  | { op: "registerTextFont"; path: string; data: Uint8Array }
  | { op: "addTextObject"; settings: TextVolumeSettings; bed?: readonly [number, number] }
  | {
      op: "addTextVolume";
      object: number;
      volumeType: TextVolumeType;
      settings: TextVolumeSettings;
      transform?: string;
    }
  | { op: "updateTextVolume"; object: number; volume: number; settings: TextVolumeSettings }
  | { op: "setTextVolumeFromSurface"; object: number; volume: number; distance: number | null; previous: number | null }
  | { op: "setTextVolumeType"; object: number; volume: number; volumeType: TextVolumeType }
  | { op: "closeTextVolume"; object: number; volume: number; text: string }
  | { op: "addSvgObject"; data: Uint8Array; path: string; bed?: readonly [number, number] }
  | {
      op: "addSvgVolume";
      object: number;
      volumeType: SvgVolumeType;
      data: Uint8Array;
      path: string;
      transform?: string;
    }
  | { op: "updateSvgVolume"; object: number; volume: number; update: SvgVolumeUpdate }
  | { op: "changeSvgFile"; object: number; volume: number; data: Uint8Array; path: string }
  | { op: "saveSvgAs"; object: number; volume: number; path: string }
  | { op: "forgetSvgPath"; object: number; volume: number }
  | { op: "bakeSvgVolume"; object: number; volume: number }
  | { op: "mirrorSvgVolume"; object: number; volume: number; axis: SvgMirrorAxis }
  | { op: "setSvgVolumeFromSurface"; object: number; volume: number; distance: number | null; previous: number | null }
  | { op: "setSvgVolumeType"; object: number; volume: number; volumeType: SvgVolumeType };
