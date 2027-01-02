import type { CurrentPrinter, DirectProjectSliceOptions, InstalledPrinters, PresetKind } from "./types.js";
import type { AllPlatesInput } from "./toolpaths.js";
import type { CatalogAmsRequest, FilamentSlotState } from "./amsSync.js";
import type { LayerRangeWorkerRequest } from "./layerRangesProtocol.js";

export type WorkerRequestHead =
  | { id: number; kind: "init"; wasmUrl: string; stepWasmUrl?: string; jsRunnerUrl?: string }
  | { id: number; kind: "printConfigDef" }
  | {
      id: number;
      kind: "settingsSearch";
      catalogJson: string;
      query: string;
      mode: string;
      optionKind: string;
    }
  | { id: number; kind: "optionScopes" }
  | { id: number; kind: "resolveDefaultBedType"; hint: string; modelId: string }
  | { id: number; kind: "orcaSlicerVersion" }
  | { id: number; kind: "allPlatesStats"; plates: AllPlatesInput[]; useInches?: boolean }
  | LayerRangeWorkerRequest
  | { id: number; kind: "cadTriangleCount"; input: Uint8Array; linearDeflection?: number; angleDeflection?: number }
  | { id: number; kind: "loadScene"; input: Uint8Array; filename?: string }
  | { id: number; kind: "smoothCornerNormals"; positions: Float32Array; indices: Uint32Array; thresholdDegrees: number }
  | { id: number; kind: "modelFileRead"; handleId: number; input: Uint8Array; filename: string }
  | {
      id: number;
      kind: "modelFileFinish";
      handleId: number;
      decisions: string;
      preferredOrientation: number;
      bedX: number;
      bedY: number;
    }
  | {
      id: number;
      kind: "modelFileFinishWithProfiles";
      handleId: number;
      sessionId: number;
      decisions: string;
      catalog: string | number;
      selection: string;
      options: string;
    }
  | { id: number; kind: "modelFileDiscard"; handleId: number }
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
      slots?: number[];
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
  | {
      id: number;
      kind: "catalogPresetCompatible";
      catalogId: number;
      presetKind: PresetKind;
      name: string;
      printer: string | undefined;
      process: string | undefined;
    }
  | {
      id: number;
      kind: "catalogDependencyChoices";
      catalogId: number;
      presetKind: PresetKind;
      activePrinter: string | undefined;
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
      options: string;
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
  | { id: number; kind: "catalogFree"; catalogId: number };
