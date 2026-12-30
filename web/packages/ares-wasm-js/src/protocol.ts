import type {
  ArrangeSettings,
  ConfigValue,
  CoordinateType,
  InstanceKey,
  LayerHeightProfileEdit,
  PaintChannel,
  PlatePictures,
  PrimitiveShape,
} from "./types.js";
import type { ExtruderSwitchRequest } from "./extruderSwitch.js";
import type { NozzleCountRequest } from "./nozzleCount.js";
import type { PlaterProjectOptionRequest } from "./purgeMode.js";
import type { BrimEarsWorkerRequest } from "./brimEarsProtocol.js";
import type { PlaterEdit } from "./protocolEdits.js";
import type { ModelFileRequest, SetPartTypeRequest } from "./primitiveProtocol.js";
import type { PaintPress } from "./platerPaint.js";
import type { ConfigRuleWorkerRequest } from "./configRuleProtocol.js";
import type { MeasureWorkerRequest } from "./measureProtocol.js";
import type { PlaterFixModelRequest } from "./fixModelProtocol.js";
import type { PlaterApplySimplifiedMeshRequest } from "./simplifyProtocol.js";
import type { WorkerRequestHead } from "./protocolCatalog.js";

export type { ClipboardEdit } from "./clipboardProtocol.js";
export type { CutArgs, CutEdit } from "./cutProtocol.js";
export type { PlaterAlignEdit } from "./alignProtocol.js";
export type { LayerRangesEdit } from "./layerRangesProtocol.js";
export type { DropEdit } from "./dropProtocol.js";
export type { PlaterEdit } from "./protocolEdits.js";

export type WorkerRequest =
  | WorkerRequestHead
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
      kind: "platerCreateFromModelFileWithProfiles";
      sessionId: number;
      input: Uint8Array;
      filename: string;
      decisions: string;
      catalog: string | number;
      selection: string;
      options: string;
    }
  | { id: number; kind: "platerCreateFromModelFiles"; sessionId: number; inputs: Uint8Array[]; batch: string }
  | {
      id: number;
      kind: "platerCreateFromModelFilesWithProfiles";
      sessionId: number;
      inputs: Uint8Array[];
      batch: string;
      catalog: string | number;
      selection: string;
      options: string;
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
  | { id: number; kind: "platerPrimitiveSizeFields"; sessionId: number; shape: PrimitiveShape }
  | SetPartTypeRequest
  | ModelFileRequest
  | PlaterApplySimplifiedMeshRequest
  | { id: number; kind: "platerLayOnFacePlanes"; sessionId: number; object: number; instance: number }
  | { id: number; kind: "platerInvalidValues"; sessionId: number }
  | BrimEarsWorkerRequest
  | { id: number; kind: "platerUsesPlateName"; sessionId: number }
  | {
      id: number;
      kind: "platerPlateTicks";
      sessionId: number;
      plate: number;
      settings?: { overrides: string } | { catalog: string | number; selection: string; options: string };
    }
  | {
      id: number;
      kind: "platerEdit";
      sessionId: number;
      edit: PlaterEdit;
      globalOverrides?: Record<string, string | string[]>;
    }
  | PlaterFixModelRequest
  | {
      id: number;
      kind: "platerLayerHeightProfile";
      sessionId: number;
      object: number;
      edit: LayerHeightProfileEdit;
      settings: { overrides: string } | { catalog: number; selection: string; options: string };
    }
  | { id: number; kind: "platerLayerHeightTexture"; sessionId: number; object: number }
  | {
      id: number;
      kind: "platerPaintedFacets";
      sessionId: number;
      object: number;
      volume: number;
      channel: PaintChannel;
    }
  | {
      id: number;
      kind: "platerPaintStep";
      sessionId: number;
      object: number;
      volume: number;
      channel: PaintChannel;
      press: PaintPress;
    }
  | { id: number; kind: "platerBoundingSphere"; sessionId: number; object: number; instance: number }
  | { id: number; kind: "platerAbsoluteRotation"; sessionId: number; object: number; instance: number }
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
      allowMixTemp?: boolean;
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
      kind: "platerSaveProject" | "platerExportGeneric3mf" | "platerExportSliced";
      sessionId: number;
      overrides: string;
      plateIds?: number[];
      gcodes?: Uint8Array[];
      pictures?: PlatePictures;
    }
  | {
      id: number;
      kind: "platerExportStl";
      sessionId: number;
      targetsJson: string | null;
      selectionJson: string | null;
      multiStls: boolean;
    }
  | PlaterProjectOptionRequest
  | NozzleCountRequest
  | ExtruderSwitchRequest
  | {
      id: number;
      kind: "platerSaveProjectWithProfiles" | "platerExportGeneric3mfWithProfiles";
      sessionId: number;
      catalog: string | number;
      selection: string;
      options: string;
      pictures?: PlatePictures;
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
  | ConfigRuleWorkerRequest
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
      dimPreviousLayers?: boolean;
      dimBrightness?: number;
      translucent?: boolean;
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
      dimPreviousLayers?: boolean;
      dimBrightness?: number;
      translucent?: boolean;
    }
  | MeasureWorkerRequest;
export type { RequestBody, WorkerResponse } from "./workerMessages.js";
