import type { FilamentSlotEdit } from "./filamentSlots.js";
import type { ClipboardEdit } from "./clipboardProtocol.js";
import type { CutEdit } from "./cutProtocol.js";
import type { DropEdit } from "./dropProtocol.js";
import type { PlateTicks } from "./layerTicks.js";
import type { PaintPress } from "./platerPaint.js";
import type { PlaterAlignEdit } from "./alignProtocol.js";
import type {
  ArrangeSettings,
  ConversionType,
  CoordinateType,
  FilamentTarget,
  InstanceKey,
  ScaleEdit,
} from "./types.js";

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
  | { op: "scaleToFit"; instances: readonly number[] }
  | { op: "centerParts"; keys: readonly number[] }
  | { op: "mirrorParts"; keys: readonly number[]; axis: 0 | 1 | 2 }
  | { op: "setFilament"; targets: readonly FilamentTarget[]; slot: number; count: number }
  | { op: "setObjectSupport"; object: number; enabled: boolean | undefined }
  | { op: "setObjectOption"; object: number; key: string; value: string | undefined }
  | { op: "resetObjectOptions"; object: number }
  | { op: "setFilamentCell"; target: FilamentTarget; slot: number; count: number }
  | { op: "remapFilaments"; object: number; targets: readonly number[] }
  | { op: "paintFacets"; object: number; volume: number; press: PaintPress }
  | { op: "erasePaint"; object: number }
  | { op: "editFilamentSlots"; edit: FilamentSlotEdit }
  | { op: "addPlate" }
  | { op: "deletePlate"; index: number }
  | { op: "movePlate"; index: number }
  | { op: "setPlateImexMode"; plate: number; mode: string }
  | { op: "setPlateImexHeadFilamentMap"; plate: number; map: Record<string, number> }
  | { op: "lockPlate"; index: number; locked: boolean }
  | { op: "setPlateTicks"; plate: number; ticks: PlateTicks }
  | { op: "selectPlate"; index: number }
  | { op: "increaseInstances" | "decreaseInstances"; object: number; num: number }
  | { op: "deleteObject"; object: number }
  | { op: "splitToObjects"; object: number; keepZ: boolean }
  | { op: "splitToParts"; object: number; volume: number }
  | { op: "centerObject"; object: number }
  | { op: "centerObjects"; objects: readonly number[] }
  | {
      op: "convertUnits";
      objects: readonly number[];
      volumes: readonly number[];
      conversion: ConversionType;
      answers: readonly boolean[];
    }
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
