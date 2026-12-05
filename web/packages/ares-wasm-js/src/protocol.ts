import type { CutConnectorEntry, CutDowel, CutOrientedEntry, CutPlug, CutSnap } from "./publicExports.js";
import type {
  CutPlacement,
  CutPlane,
  FilamentSlotEdit,
  FilamentTarget,
  FlushingVolumesRoute,
  ArrangeSettings,
  ConfigValue,
  CurrentPrinter,
  DirectProjectSliceOptions,
  InstalledPrinters,
  PresetKind,
  LayerHeightProfileEdit,
  ScaleEdit,
  SlicingStatus,
} from "./types.js";

import type { AmsSyncRequest, FilamentSlotState } from "./presetCatalog.js";

type Vec3 = [number, number, number];

type CutToParts = {
  keepAsParts: true;
  connectors?: never;
  dowel?: never;
  dowels?: never;
  plug?: never;
  plugs?: never;
  snap?: never;
  snaps?: never;
};
type CutWithConnector = (
  | { dowel: CutDowel; dowels?: never; plug?: never; plugs?: never; snap?: never; snaps?: never }
  | {
      dowels: readonly [CutDowel, CutDowel];
      dowel?: never;
      plug?: never;
      plugs?: never;
      snap?: never;
      snaps?: never;
      keepUpper?: never;
      keepLower?: never;
      placement?: never;
    }
  | { plug: CutPlug; dowel?: never; dowels?: never; plugs?: never; snap?: never; snaps?: never }
  | { plugs: readonly CutPlug[]; dowel?: never; dowels?: never; plug?: never; snap?: never; snaps?: never }
  | { snap: CutSnap; dowel?: never; dowels?: never; plug?: never; plugs?: never; snaps?: never }
  | {
      snaps: readonly [CutSnap, CutSnap];
      snap?: never;
      dowel?: never;
      dowels?: never;
      plug?: never;
      plugs?: never;
      keepUpper?: never;
      keepLower?: never;
      placement?: never;
    }
) & { keepAsParts?: never; connectors?: never };
type CutWithConnectorList<List = readonly CutConnectorEntry[]> = {
  connectors: List;
  dowel?: never;
  dowels?: never;
  plug?: never;
  plugs?: never;
  snap?: never;
  snaps?: never;
  keepAsParts?: never;
  keepUpper?: never;
  keepLower?: never;
  placement?: never;
};
type CutResult =
  | CutToParts
  | CutWithConnector
  | {
      keepUpper: boolean;
      keepLower: boolean;
      placement?: CutPlacement;
      dowels?: never;
      snaps?: never;
      connectors?: never;
    };

type CutWithOrientedConnector = CutWithConnectorList<readonly [CutOrientedEntry, ...CutOrientedEntry[]]>;
export type CutEdit = { op: "cut"; object: number; instance: number } & (
  | { plane: CutPlane; result: CutResult }
  | { plane: number; result: CutWithConnectorList }
  | { plane: Exclude<CutPlane, number>; result: CutWithOrientedConnector }
);

export type CutArgs =
  | [
      object: number,
      instance: number,
      plane: CutPlane,
      keepUpper: boolean,
      keepLower: boolean,
      placement?: CutPlacement,
    ]
  | [object: number, instance: number, plane: CutPlane, result: CutToParts]
  | [object: number, instance: number, plane: Exclude<CutPlane, number>, result: CutWithOrientedConnector]
  | [object: number, instance: number, z: number, result: CutWithConnector | CutWithConnectorList];

/** One plater session edit; `object` and `instance` index `Scene.objects` and its `instances`. */
export type PlaterEdit =
  | { op: "autoOrient"; selectedObject: number | null; currentPlate: number | null }
  | { op: "translate"; object: number; instance: number; displacement: Vec3 }
  | { op: "setPosition"; object: number; instance: number; axis: 0 | 1 | 2; value: number }
  | { op: "rotate"; object: number; instance: number; radians: Vec3 }
  | { op: "layOnFace"; object: number; instance: number; normal: Vec3 }
  | CutEdit
  | { op: "setAbsoluteRotation"; object: number; instance: number; axis: 0 | 1 | 2; degrees: number }
  | { op: "setScale" | "setSize"; object: number; instance: number; edit: ScaleEdit }
  | { op: "scale"; object: number; instance: number; factor: Vec3 }
  | { op: "mirror"; object: number; instance: number; axis: 0 | 1 | 2 }
  | { op: "scaleToFit"; object: number; instance: number }
  | { op: "setFilament"; targets: readonly FilamentTarget[]; slot: number; count: number }
  | { op: "setObjectSupport"; object: number; enabled: boolean | undefined }
  | { op: "setFilamentCell"; target: FilamentTarget; slot: number; count: number }
  | { op: "editFilamentSlots"; edit: FilamentSlotEdit }
  | { op: "addPlate" }
  | { op: "deletePlate"; index: number }
  | { op: "lockPlate"; index: number; locked: boolean }
  | { op: "selectPlate"; index: number }
  | { op: "increaseInstances" | "decreaseInstances"; object: number; num: number }
  | { op: "deleteObject"; object: number }
  | { op: "deleteInstance"; object: number; instance: number }
  | { op: "deleteAllObjects" }
  | { op: "deletePlateObjects" }
  | { op: "setNumberOfCopies"; object: number; num: number }
  | { op: "arrange"; plate: number | undefined; settings: ArrangeSettings };

export type WorkerRequest =
  | { id: number; kind: "init"; wasmUrl: string; jsRunnerUrl?: string }
  | { id: number; kind: "printConfigDef" }
  | { id: number; kind: "resolveDefaultBedType"; hint: string; modelId: string }
  | { id: number; kind: "orcaSlicerVersion" }
  | { id: number; kind: "cadTriangleCount"; input: Uint8Array; linearDeflection?: number; angleDeflection?: number }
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
  | { id: number; kind: "projectSessionSlice"; sessionId: number; overrides: string }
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
  | { id: number; kind: "exportPlateSlicedFile"; input: Uint8Array; filename: string }
  | { id: number; kind: "parsePresetBundle"; input: Uint8Array; filename: string }
  | { id: number; kind: "filterCompatiblePresets"; catalog: string; printer: string; process: string | undefined }
  | { id: number; kind: "loadPresetBundle"; catalog: string | number }
  | { id: number; kind: "catalogCreate"; catalogId: number }
  | { id: number; kind: "catalogAddVendor"; catalogId: number; input: Uint8Array }
  | { id: number; kind: "catalogAddImport"; catalogId: number; input: Uint8Array; filename: string }
  | { id: number; kind: "catalogFilter"; catalogId: number; printer: string; process: string | undefined }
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
      kind: "catalogPresetValues";
      catalogId: number;
      presetKind: PresetKind;
      names: string[];
      keys: string[];
    }
  | { id: number; kind: "catalogProcessConfig" | "catalogProcessNameTaken"; catalogId: number; name: string }
  | { id: number; kind: "catalogProcessDirtyOptions"; catalogId: number; name: string; edits: string }
  | { id: number; kind: "catalogProcessSaveAs"; catalogId: number; source: string; name: string; edits: string }
  | { id: number; kind: "catalogPrinterModelInfo"; catalogId: number; model: string }
  | { id: number; kind: "catalogInstalledFilaments"; catalogId: number; installed: string[] }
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
  | { id: number; kind: "catalogSyncAmsList"; catalogId: number; request: AmsSyncRequest }
  | { id: number; kind: "catalogSetInstalledPrinters"; catalogId: number; installed: InstalledPrinters }
  | { id: number; kind: "catalogSystemPrinter"; catalogId: number; model: string; variant: string }
  | { id: number; kind: "catalogCompatiblePrint"; catalogId: number; printer: string; current: string | undefined }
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
      catalog: string;
      currentCatalog?: string;
      selection: string;
      options: string;
    }
  | { id: number; kind: "platerCurrentProfiles"; sessionId: number; overrides: string }
  | { id: number; kind: "platerCreate"; sessionId: number; input: Uint8Array; filename: string }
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
  | { id: number; kind: "platerCreateFromStlFiles"; sessionId: number; inputs: Uint8Array[]; batch: string }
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
  | { id: number; kind: "platerLayOnFacePlanes"; sessionId: number; object: number; instance: number }
  | { id: number; kind: "platerInvalidValues"; sessionId: number }
  | { id: number; kind: "platerEdit"; sessionId: number; edit: PlaterEdit }
  | {
      id: number;
      kind: "platerLayerHeightProfile";
      sessionId: number;
      object: number;
      edit: LayerHeightProfileEdit;
      settings: { overrides: string } | { catalog: number; selection: string; options: string };
    }
  | { id: number; kind: "platerLayerHeightTexture"; sessionId: number; object: number }
  | { id: number; kind: "platerBoundingSphere"; sessionId: number; object: number; instance: number }
  | { id: number; kind: "platerAbsoluteRotation"; sessionId: number; object: number; instance: number }
  | { id: number; kind: "platerScaleAndSize"; sessionId: number; object: number; instance: number }
  | { id: number; kind: "platerSetInstalledVendors"; sessionId: number; catalogId: number }
  | { id: number; kind: "platerArrangeSettings"; sessionId: number }
  | { id: number; kind: "platerShownArrangeSettings"; sessionId: number; settings: ArrangeSettings }
  | { id: number; kind: "platerSlice"; sessionId: number; plate: number | undefined; overrides: string }
  | {
      id: number;
      kind: "platerSliceWithProfiles";
      sessionId: number;
      plate: number | undefined;
      catalog: string | number;
      selection: string;
      options: string;
    }
  | { id: number; kind: "platerSaveProject"; sessionId: number; overrides: string }
  | { id: number; kind: "platerFlushingVolumes"; sessionId: number; route: FlushingVolumesRoute }
  | {
      id: number;
      kind: "platerSaveProjectWithProfiles";
      sessionId: number;
      catalog: string | number;
      selection: string;
      options: string;
    }
  | { id: number; kind: "platerPreview"; sessionId: number; plate: number }
  | { id: number; kind: "platerPlateFilamentGrouping"; sessionId: number; index: number }
  | {
      id: number;
      kind: "platerSetPlateFilamentGrouping";
      sessionId: number;
      index: number;
      mode: string;
      maps: readonly number[] | undefined;
    }
  | { id: number; kind: "platerTakeSnapshot"; sessionId: number; snapshotId: number }
  | { id: number; kind: "platerLoadSnapshot"; sessionId: number; snapshotId: number }
  | { id: number; kind: "platerDropSnapshots"; sessionId: number; snapshotIds: number[] }
  | { id: number; kind: "platerFree"; sessionId: number }
  | { id: number; kind: "decodeConfigValues"; entries: [string, string][] }
  | { id: number; kind: "encodeConfigValues"; entries: [string, ConfigValue][] }
  | { id: number; kind: "viewRange"; layers: [number, number]; visibleRoles: number; visibleOptions: number }
  | { id: number; kind: "viewColors"; viewType: string; visibleRoles: number; visibleOptions: number }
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
  | { id: number; kind: "movesHigher"; higher: number; viewType: string; visibleRoles: number; visibleOptions: number };

/** A request before the client assigns its `id`. */
export type RequestBody = WorkerRequest extends infer R ? (R extends unknown ? Omit<R, "id"> : never) : never;

export type WorkerResponse =
  | { id: number; status: SlicingStatus }
  | { id: number; ok: true; value: unknown }
  | { id: number; ok: false; error: string }
  // The module trapped: every open and later request fails with this text.
  | { crash: string };
