import type {
  ArrangeSettings,
  ConfigValue,
  PlatePictures,
  CurrentPrinter,
  DirectProjectSliceOptions,
  InstalledPrinters,
  PaintChannel,
  PresetKind,
  LayerHeightProfileEdit,
  CoordinateType,
  InstanceKey,
  PrimitiveShape,
} from "./types.js";
import type { CatalogAmsRequest, FilamentSlotState } from "./amsSync.js";
import type { ExtruderSwitchRequest } from "./extruderSwitch.js";
import type { NozzleCountRequest } from "./nozzleCount.js";
import type { PlaterProjectOptionRequest } from "./purgeMode.js";
import type { BrimEarsWorkerRequest } from "./brimEarsProtocol.js";
import type { PlaterEdit } from "./protocolEdits.js";
import type { GeometryFileReadRequest, ModelFileRequest, SetPartTypeRequest } from "./primitiveProtocol.js";
import type { PaintPress } from "./platerPaint.js";
import type { AllPlatesInput } from "./toolpaths.js";
import type { ConfigRuleWorkerRequest } from "./configRuleProtocol.js";
import type { LayerRangeWorkerRequest } from "./layerRangesProtocol.js";
import type { MeasureWorkerRequest } from "./measureProtocol.js";
import type { PlaterFixModelRequest } from "./fixModelProtocol.js";
import type { PlaterApplySimplifiedMeshRequest } from "./simplifyProtocol.js";
export type { ClipboardEdit } from "./clipboardProtocol.js";
export type { CutArgs, CutEdit } from "./cutProtocol.js";
export type { PlaterAlignEdit } from "./alignProtocol.js";
export type { LayerRangesEdit } from "./layerRangesProtocol.js";
export type { DropEdit } from "./dropProtocol.js";
export type { PlaterEdit } from "./protocolEdits.js";

export type WorkerRequest =
  | { id: number; kind: "init"; wasmUrl: string; jsRunnerUrl?: string }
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
  | { id: number; kind: "bedShapeCreate"; points: string; texture: string; model: string }
  | { id: number; kind: "bedShapeRequest"; sessionId: number; op: string; a: string; b: string }
  | { id: number; kind: "bedShapeLoadStl"; sessionId: number; filename: string; input: Uint8Array }
  | { id: number; kind: "bedShapeClose"; sessionId: number }
  | { id: number; kind: "cadTriangleCount"; input: Uint8Array; linearDeflection?: number; angleDeflection?: number }
  | { id: number; kind: "loadScene"; input: Uint8Array; filename?: string }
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
      kind: "platerCreateEmptyWithProfiles";
      sessionId: number;
      catalog: string | number;
      selection: string;
      options: string;
    }
  | { id: number; kind: "zipArchiveOpen"; archiveId: number; input: Uint8Array }
  | { id: number; kind: "zipArchiveRead"; archiveId: number; index: number }
  | { id: number; kind: "zipArchiveClose"; archiveId: number }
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
      kind: "validateWithProfiles";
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
  | { id: number; kind: "catalogFilamentCreateChoices"; catalogId: number; filamentType: string; installed?: string[] }
  | { id: number; kind: "catalogFilamentCreatePlan"; catalogId: number; request: string }
  | {
      id: number;
      kind: "catalogFilamentCreateId";
      catalogId: number;
      presetName: string;
      tableJson: string;
      timestamp?: string;
    }
  | { id: number; kind: "catalogCloneFilamentPresets"; catalogId: number; request: string }
  | { id: number; kind: "catalogCustomFilaments"; catalogId: number }
  | { id: number; kind: "catalogPrinterCreateOptions"; catalogId: number }
  | { id: number; kind: "catalogPrinterCreateChoices"; catalogId: number }
  | { id: number; kind: "catalogPrinterCreatePlan"; catalogId: number; request: string }
  | { id: number; kind: "catalogCreatePrinterPresets"; catalogId: number; request: string }
  | {
      id: number;
      kind: "catalogPrinterPage2Choices";
      catalogId: number;
      vendor: string | null;
      selectedPrinter: string | null;
      nozzle: number;
    }
  | { id: number; kind: "catalogPrinterPage2Presets"; catalogId: number; basePrinter: string | null; template: boolean }
  | { id: number; kind: "catalogPrinterCreateNameExists"; catalogId: number; printerName: string }
  | { id: number; kind: "catalogPrinterCreateMessage"; catalogId: number; messageKind: string; failures: string }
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
      kind: "catalogPresetConfig" | "catalogPresetNameTaken";
      catalogId: number;
      presetKind: PresetKind;
      name: string;
    }
  | {
      id: number;
      kind: "catalogPresetCheckName";
      catalogId: number;
      presetKind: PresetKind;
      name: string;
      selected?: string;
      context?: string;
    }
  | {
      id: number;
      kind: "catalogPresetInfo";
      catalogId: number;
      presetKind: PresetKind;
      name: string;
    }
  | {
      id: number;
      kind: "catalogPresetCanDelete" | "catalogDeletePreset" | "catalogPresetDeletePrompt";
      catalogId: number;
      presetKind: PresetKind;
      name: string;
    }
  | {
      id: number;
      kind: "catalogPresetDeleteReplacement";
      catalogId: number;
      presetKind: PresetKind;
      name: string;
      installed: string;
    }
  | {
      id: number;
      kind: "catalogPresetUserPresetsForPrinter";
      catalogId: number;
      printer: string;
    }
  | {
      id: number;
      kind: "catalogPresetTemperatureWarning";
      catalogId: number;
      name: string;
      edits: string;
    }
  | {
      id: number;
      kind: "catalogBedAssets";
      catalogId: number;
      name: string;
      edits: string;
      bedType: string;
    }
  | { id: number; kind: "catalogReplaceImport"; catalogId: number; input: Uint8Array; filename: string }
  | {
      id: number;
      kind: "catalogPresetDirtyOptions";
      catalogId: number;
      presetKind: PresetKind;
      name: string;
      edits: string;
      deep: boolean;
      extrudersCount?: number;
    }
  | {
      id: number;
      kind: "catalogPresetSaveAs";
      catalogId: number;
      presetKind: PresetKind;
      source: string;
      name: string;
      edits: string;
      options: string;
    }
  | {
      id: number;
      kind: "catalogPresetChangeRows";
      catalogId: number;
      presetKind: PresetKind;
      name: string;
      edits: string;
    }
  | {
      id: number;
      kind: "catalogPresetTransfer";
      catalogId: number;
      presetKind: PresetKind;
      name: string;
      edits: string;
      target: string;
    }
  | {
      id: number;
      kind: "catalogPresetSavedConfig";
      catalogId: number;
      presetKind: PresetKind;
      name: string;
      edits: string;
      selected: string;
    }
  | {
      id: number;
      kind: "catalogPresetKeepConfig";
      catalogId: number;
      presetKind: PresetKind;
      name: string;
      edits: string;
      selected: string;
    }
  | { id: number; kind: "catalogProjectPresetPrompt"; catalogId: number; leave: string; projectSaved: boolean }
  | { id: number; kind: "catalogRememberedPresetAction"; catalogId: number; value?: number; actions: string[] }
  | { id: number; kind: "catalogSaveNeedsNameDialog"; catalogId: number; info: string }
  | { id: number; kind: "catalogUnsavedHeader"; catalogId: number; name: string; transfer: boolean }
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
  | {
      id: number;
      kind: "platerApplyConfigChange";
      sessionId: number;
      catalog: string | number;
      selection: string;
      options: string;
    }
  | { id: number; kind: "platerScene"; sessionId: number }
  | { id: number; kind: "platerCenterOfMass"; sessionId: number; densities: number[] }
  | {
      id: number;
      kind: "platerCenterOfMassTransform";
      sessionId: number;
      markerId: number;
      object: number;
      instance: number;
      delta: number[];
    }
  | { id: number; kind: "platerCenterOfMassFree"; sessionId: number; markerId: number }
  | { id: number; kind: "platerPrimitiveSizeFields"; sessionId: number; shape: PrimitiveShape }
  | SetPartTypeRequest
  | ModelFileRequest
  | GeometryFileReadRequest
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
      kind: "platerValidate";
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
      kind: "platerValidateWithProfiles";
      sessionId: number;
      plate: number | undefined;
      catalog: string | number;
      selection: string;
      options: string;
      allowMixTemp?: boolean;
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
  | {
      id: number;
      kind: "platerExportSlicedWithProfiles";
      sessionId: number;
      catalog: string | number;
      selection: string;
      options: string;
      plateIds: number[];
      gcodes: Uint8Array[];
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
  | { id: number; kind: "canExportToolpaths" }
  | { id: number; kind: "exportToolpathsObj"; filename: string }
  | MeasureWorkerRequest;
export type { RequestBody, WorkerResponse } from "./workerMessages.js";
