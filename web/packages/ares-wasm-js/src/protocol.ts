import type { ConfigValue, CurrentPrinter, DirectProjectSliceOptions, InstalledPrinters, PresetKind } from "./types.js";
import type { CatalogAmsRequest, FilamentSlotState } from "./amsSync.js";
import type { PlaterWorkerRequest } from "./platerRequestProtocol.js";

export type { ClipboardEdit } from "./clipboardProtocol.js";
export type { PlaterEdit } from "./platerEditProtocol.js";
export type { CutArgs, CutEdit } from "./cutProtocol.js";
export type { PlaterAlignEdit } from "./alignProtocol.js";
export type { DropEdit } from "./dropProtocol.js";
/** One plater session edit; `object` and `instance` index `Scene.objects` and its `instances`. */
export type WorkerRequest =
  | { id: number; kind: "init"; wasmUrl: string; jsRunnerUrl?: string }
  | { id: number; kind: "printConfigDef" }
  | { id: number; kind: "resolveDefaultBedType"; hint: string; modelId: string }
  | { id: number; kind: "orcaSlicerVersion" }
  | { id: number; kind: "cadTriangleCount"; input: Uint8Array; linearDeflection?: number; angleDeflection?: number }
  | { id: number; kind: "loadScene"; input: Uint8Array; filename: string }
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
  | { id: number; kind: "exportPlateSlicedFile"; input: Uint8Array; filename: string; gcode: Uint8Array }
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
  | { id: number; kind: "catalogPrinterPresetVariant"; catalogId: number; name: string }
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
  | CatalogAmsRequest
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
      catalog: string | number;
      currentCatalog?: string;
      selection: string;
      options: string;
    }
  | PlaterWorkerRequest
  | { id: number; kind: "filamentTypeDisplay"; config: string; slot: number }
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
