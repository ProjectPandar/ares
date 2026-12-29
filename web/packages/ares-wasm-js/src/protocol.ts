import type { FilamentSlotEdit } from "./filamentSlots.js";
import type { ClipboardEdit } from "./clipboardProtocol.js";
import type { CutEdit } from "./cutProtocol.js";
import type { DropEdit } from "./dropProtocol.js";
import type { PlateTicks } from "./layerTicks.js";
import type { PaintPress } from "./platerPaint.js";
import type {
  FilamentTarget,
  ArrangeSettings,
  ConfigValue,
  CurrentPrinter,
  DirectProjectSliceOptions,
  InstalledPrinters,
  PresetKind,
  LayerHeightProfileEdit,
  CoordinateType,
  InstanceKey,
  ScaleEdit,
} from "./types.js";
import type { CatalogAmsRequest, FilamentSlotState } from "./amsSync.js";
import type { ExtruderSwitchRequest } from "./extruderSwitch.js";
import type { NozzleCountRequest } from "./nozzleCount.js";
import type { PlaterProjectOptionRequest } from "./purgeMode.js";
import type { PlaterAlignEdit } from "./alignProtocol.js";
import type { LayerRangesEdit } from "./layerRangesProtocol.js";
type Vec3 = [number, number, number];
export type { ClipboardEdit } from "./clipboardProtocol.js";
export type { CutArgs, CutEdit } from "./cutProtocol.js";
export type { PlaterAlignEdit } from "./alignProtocol.js";
export type { LayerRangesEdit } from "./layerRangesProtocol.js";
export type { DropEdit } from "./dropProtocol.js";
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
      op: "setAbsoluteRotation";
      object: number;
      instance: number;
      axis: 0 | 1 | 2;
      degrees: number;
    }
  | {
      op: "setScale" | "setSize";
      object: number;
      instance: number;
      edit: ScaleEdit;
      coordinates: CoordinateType;
    }
  | {
      op: "scale";
      object: number;
      instance: number;
      factor: Vec3;
      coordinates: CoordinateType;
    }
  | { op: "mirror"; object: number; instance: number; axis: 0 | 1 | 2 }
  | { op: "scaleToFit"; object: number; instance: number }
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
  | { op: "paintFacets"; object: number; volume: number; press: PaintPress }
  | { op: "erasePaint"; object: number }
  | { op: "editFilamentSlots"; edit: FilamentSlotEdit }
  | { op: "addPlate" }
  | { op: "deletePlate"; index: number }
  | { op: "lockPlate"; index: number; locked: boolean }
  | { op: "setPlateTicks"; plate: number; ticks: PlateTicks }
  | { op: "selectPlate"; index: number }
  | {
      op: "increaseInstances" | "decreaseInstances";
      object: number;
      num: number;
    }
  | { op: "deleteObject"; object: number }
  | { op: "splitToObjects"; object: number; keepZ: boolean }
  | { op: "splitToParts"; object: number; volume: number }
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
  | { op: "arrange"; plate: number | undefined; settings: ArrangeSettings };

export type WorkerRequest =
  | { id: number; kind: "init"; wasmUrl: string; jsRunnerUrl?: string }
  | { id: number; kind: "printConfigDef" }
  | { id: number; kind: "optionScopes" }
  | { id: number; kind: "resolveDefaultBedType"; hint: string; modelId: string }
  | { id: number; kind: "orcaSlicerVersion" }
  | { id: number; kind: "parseLayerRangeBound"; text: string }
  | {
      id: number;
      kind: "cadTriangleCount";
      input: Uint8Array;
      linearDeflection?: number;
      angleDeflection?: number;
    }
  | { id: number; kind: "loadScene"; input: Uint8Array }
  | {
      id: number;
      kind: "sliceProject";
      input: Uint8Array;
      plate: number | undefined;
      overrides: string;
      catalog: string | number | undefined;
      plugin?: DirectProjectSliceOptions["gcodePlugin"];
      jsPlugin?: DirectProjectSliceOptions["jsGCodePlugin"];
    }
  | {
      id: number;
      kind: "projectSessionOpen";
      sessionId: number;
      input: Uint8Array;
      plate: number | undefined;
      catalogJson: string | undefined;
    }
  | {
      id: number;
      kind: "projectSessionReplace";
      sessionId: number;
      plugin: NonNullable<DirectProjectSliceOptions["gcodePlugin"]> | null;
    }
  | {
      id: number;
      kind: "projectSessionSlice";
      sessionId: number;
      overrides: string;
    }
  | { id: number; kind: "projectSessionClose"; sessionId: number }
  | {
      id: number;
      kind: "sliceWithProfiles";
      input: Uint8Array;
      filename: string;
      catalog: string | number;
      selection: string;
      options: string;
    }
  | {
      id: number;
      kind: "placementScene";
      input: Uint8Array;
      filename: string;
      catalog: string | number;
      selection: string;
      options: string;
    }
  | {
      id: number;
      kind: "profileSettings";
      input: Uint8Array;
      filename: string;
      catalog: string | number;
      selection: string;
      options: string;
    }
  | {
      id: number;
      kind: "recalculateFlushingVolumes";
      catalogId: number;
      selection: string;
      options: string;
      slot?: number;
    }
  | { id: number; kind: "sliceStl"; input: Uint8Array; options: string }
  | {
      id: number;
      kind: "exportPlateSlicedFile";
      input: Uint8Array;
      filename: string;
      gcode: Uint8Array;
    }
  | {
      id: number;
      kind: "parsePresetBundle";
      input: Uint8Array;
      filename: string;
    }
  | {
      id: number;
      kind: "filterCompatiblePresets";
      catalog: string;
      printer: string;
      process: string | undefined;
    }
  | { id: number; kind: "loadPresetBundle"; catalog: string | number }
  | { id: number; kind: "catalogCreate"; catalogId: number }
  | {
      id: number;
      kind: "catalogAddVendor";
      catalogId: number;
      input: Uint8Array;
    }
  | {
      id: number;
      kind: "catalogAddImport";
      catalogId: number;
      input: Uint8Array;
      filename: string;
    }
  | {
      id: number;
      kind: "catalogFilter";
      catalogId: number;
      printer: string;
      process: string | undefined;
    }
  | { id: number; kind: "catalogPrinters"; catalogId: number }
  | { id: number; kind: "catalogPrinterModels"; catalogId: number }
  | {
      id: number;
      kind: "catalogSimilarPrinter";
      catalogId: number;
      model: string;
      variant: string;
      current: CurrentPrinter;
    }
  | {
      id: number;
      kind: "catalogPrinterPresetVariant";
      catalogId: number;
      name: string;
    }
  | {
      id: number;
      kind: "catalogPrinterPresetOfVariant";
      catalogId: number;
      variant: string;
      current: CurrentPrinter;
    }
  | {
      id: number;
      kind: "catalogPresetValues";
      catalogId: number;
      presetKind: PresetKind;
      names: string[];
      keys: string[];
    }
  | {
      id: number;
      kind: "catalogProcessConfig" | "catalogProcessNameTaken";
      catalogId: number;
      name: string;
    }
  | {
      id: number;
      kind: "catalogProcessDirtyOptions";
      catalogId: number;
      name: string;
      edits: string;
    }
  | {
      id: number;
      kind: "catalogProcessSaveAs";
      catalogId: number;
      source: string;
      name: string;
      edits: string;
    }
  | {
      id: number;
      kind: "catalogPrinterModelInfo";
      catalogId: number;
      model: string;
    }
  | {
      id: number;
      kind: "catalogInstalledFilaments";
      catalogId: number;
      installed: string[];
    }
  | {
      id: number;
      kind: "catalogSelectCompatibleFilaments";
      catalogId: number;
      printer: string;
      process?: string;
      filaments: string[];
      installed: string[];
    }
  | {
      id: number;
      kind: "catalogNormalizeFilamentSlots";
      catalogId: number;
      printer: string;
      state: Partial<FilamentSlotState> & { filaments: string[] };
    }
  | CatalogAmsRequest
  | {
      id: number;
      kind: "catalogSetInstalledPrinters";
      catalogId: number;
      installed: InstalledPrinters;
    }
  | {
      id: number;
      kind: "catalogSystemPrinter";
      catalogId: number;
      model: string;
      variant: string;
    }
  | {
      id: number;
      kind: "catalogCompatiblePrint";
      catalogId: number;
      printer: string;
      current: string | undefined;
    }
  | { id: number; kind: "catalogGuideFilaments"; catalogId: number }
  | { id: number; kind: "guideModels"; input: Uint8Array }
  | { id: number; kind: "catalogFree"; catalogId: number }
  | {
      id: number;
      kind: "importThreeMf";
      sessionId: number;
      input: Uint8Array;
      filename: string;
      strategy: number;
      catalog: string | number;
      currentCatalog?: string;
      selection: string;
      options: string;
    }
  | {
      id: number;
      kind: "platerCurrentProfiles";
      sessionId: number;
      overrides: string;
    }
  | {
      id: number;
      kind: "platerCreate";
      sessionId: number;
      input: Uint8Array;
      filename: string;
    }
  | {
      id: number;
      kind: "platerCreateWithProfiles";
      sessionId: number;
      input: Uint8Array;
      filename: string;
      catalog: string | number;
      selection: string;
      options: string;
    }
  | {
      id: number;
      kind: "platerCreateFromStlFiles";
      sessionId: number;
      inputs: Uint8Array[];
      batch: string;
    }
  | {
      id: number;
      kind: "platerCreateFromStlFilesWithProfiles";
      sessionId: number;
      inputs: Uint8Array[];
      batch: string;
      catalog: string | number;
      selection: string;
      options: string;
    }
  | {
      id: number;
      kind: "platerCreateFromStep";
      sessionId: number;
      input: Uint8Array;
      stepImport: string;
    }
  | {
      id: number;
      kind: "platerCreateFromStepWithProfiles";
      sessionId: number;
      input: Uint8Array;
      stepImport: string;
      catalog: string | number;
      selection: string;
      options: string;
    }
  | {
      id: number;
      kind: "platerProfileSettings";
      sessionId: number;
      catalog: string | number;
      selection: string;
      options: string;
    }
  | { id: number; kind: "platerScene"; sessionId: number }
  | {
      id: number;
      kind: "platerLayOnFacePlanes";
      sessionId: number;
      object: number;
      instance: number;
    }
  | { id: number; kind: "platerInvalidValues"; sessionId: number }
  | { id: number; kind: "platerConfigRuleSceneFacts"; sessionId: number }
  | {
      id: number;
      kind: "platerConfigRuleProjectFacts";
      sessionId: number;
      processConfig: string;
      filamentFacts: string;
    }
  | { id: number; kind: "platerPlateTicks"; sessionId: number; plate: number }
  | {
      id: number;
      kind: "platerEdit";
      sessionId: number;
      edit: PlaterEdit;
      globalOverrides?: Record<string, string | string[]>;
    }
  | {
      id: number;
      kind: "platerLayerHeightProfile";
      sessionId: number;
      object: number;
      edit: LayerHeightProfileEdit;
      settings: { overrides: string } | { catalog: number; selection: string; options: string };
    }
  | {
      id: number;
      kind: "platerLayerHeightTexture";
      sessionId: number;
      object: number;
    }
  | {
      id: number;
      kind: "platerPaintedFacets";
      sessionId: number;
      object: number;
      volume: number;
    }
  | {
      id: number;
      kind: "platerBoundingSphere";
      sessionId: number;
      object: number;
      instance: number;
    }
  | {
      id: number;
      kind: "platerAbsoluteRotation";
      sessionId: number;
      object: number;
      instance: number;
    }
  | {
      id: number;
      kind: "platerInstanceFrame";
      sessionId: number;
      object: number;
      instance: number;
      coordinates: CoordinateType;
    }
  | {
      id: number;
      kind: "platerScaleAndSize";
      sessionId: number;
      object: number;
      instance: number;
      coordinates: CoordinateType;
    }
  | {
      id: number;
      kind: "platerSetInstalledVendors";
      sessionId: number;
      catalogId: number;
    }
  | { id: number; kind: "platerArrangeSettings"; sessionId: number }
  | {
      id: number;
      kind: "platerShownArrangeSettings";
      sessionId: number;
      settings: ArrangeSettings;
    }
  | {
      id: number;
      kind: "platerSlice";
      sessionId: number;
      plate: number | undefined;
      overrides: string;
    }
  | {
      id: number;
      kind: "platerSliceWithProfiles";
      sessionId: number;
      plate: number | undefined;
      catalog: string | number;
      selection: string;
      options: string;
    }
  | {
      id: number;
      kind: "platerSaveProject";
      sessionId: number;
      overrides: string;
    }
  | PlaterProjectOptionRequest
  | NozzleCountRequest
  | ExtruderSwitchRequest
  | {
      id: number;
      kind: "platerSaveProjectWithProfiles";
      sessionId: number;
      catalog: string | number;
      selection: string;
      options: string;
    }
  | { id: number; kind: "platerPreview"; sessionId: number; plate: number }
  | {
      id: number;
      kind: "platerPlateFilamentGrouping";
      sessionId: number;
      index: number;
    }
  | {
      id: number;
      kind: "platerShowsFlushOptions";
      sessionId: number;
      object: number;
    }
  | {
      id: number;
      kind: "platerCanDropObjects";
      sessionId: number;
      selection: readonly InstanceKey[];
    }
  | {
      id: number;
      kind: "platerWouldSplitLeaveFloatingParts";
      sessionId: number;
      object: number;
    }
  | {
      id: number;
      kind: "platerCanDropParts";
      sessionId: number;
      parts: readonly [number, number, number][];
    }
  | {
      id: number;
      kind: "platerSetPlateFilamentGrouping";
      sessionId: number;
      index: number;
      mode: string;
      maps: readonly number[] | undefined;
    }
  | {
      id: number;
      kind: "platerPlateFilamentSequences";
      sessionId: number;
      index: number;
    }
  | {
      id: number;
      kind: "platerSetPlateFilamentSequences";
      sessionId: number;
      index: number;
      sequences: string;
    }
  | {
      id: number;
      kind: "platerPlateSpiralMode";
      sessionId: number;
      index: number;
      globalOverrides?: Record<string, string | string[]>;
    }
  | {
      id: number;
      kind: "platerSetPlateSpiralMode";
      sessionId: number;
      index: number;
      value: boolean | undefined;
      globalOverrides?: Record<string, string | string[]>;
    }
  | {
      id: number;
      kind: "platerTakeSnapshot";
      sessionId: number;
      snapshotId: number;
    }
  | {
      id: number;
      kind: "platerLoadSnapshot";
      sessionId: number;
      snapshotId: number;
    }
  | {
      id: number;
      kind: "platerDropSnapshots";
      sessionId: number;
      snapshotIds: number[];
    }
  | { id: number; kind: "platerFree"; sessionId: number }
  | { id: number; kind: "filamentTypeDisplay"; config: string; slot: number }
  | { id: number; kind: "configRules"; request: string }
  | { id: number; kind: "configRulePrinterKeys" }
  | { id: number; kind: "configRulePlateFilamentSelectors" }
  | { id: number; kind: "decodeConfigValues"; entries: [string, string][] }
  | { id: number; kind: "encodeConfigValues"; entries: [string, ConfigValue][] }
  | {
      id: number;
      kind: "viewRange";
      layers: [number, number];
      visibleRoles: number;
      visibleOptions: number;
    }
  | {
      id: number;
      kind: "viewColors";
      viewType: string;
      visibleRoles: number;
      visibleOptions: number;
    }
  | {
      id: number;
      kind: "prepareViewerTextures";
      maxTextureSize: number;
      probes?: boolean;
      includeRawArrays?: boolean;
    }
  | {
      id: number;
      kind: "movesSlider";
      layers: [number, number];
      visibleRoles: number;
      visibleOptions: number;
      higher?: number;
    }
  | {
      id: number;
      kind: "movesHigher";
      higher: number;
      viewType: string;
      visibleRoles: number;
      visibleOptions: number;
      cachedColors?: boolean;
    };

export type { RequestBody, WorkerResponse } from "./workerMessages.js";
