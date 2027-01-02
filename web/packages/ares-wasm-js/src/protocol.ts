import type {
  ArrangeSettings,
  ConfigValue,
  CoordinateType,
  InstanceKey,
  LayerHeightProfileEdit,
  PaintChannel,
  PlatePictures,
  PresetKind,
  PrimitiveShape,
} from "./types.js";
import type { ExtruderSwitchRequest } from "./extruderSwitch.js";
import type { NozzleCountRequest } from "./nozzleCount.js";
import type { PlaterProjectOptionRequest } from "./purgeMode.js";
import type { BrimEarsWorkerRequest } from "./brimEarsProtocol.js";
import type { PlaterEdit } from "./protocolEdits.js";
export type { TextVolumeSettings, TextVolumeType } from "./textVolume.js";
export type { SvgMirrorAxis, SvgVolumeSettings, SvgVolumeType, SvgVolumeUpdate } from "./svgVolume.js";
import type { GeometryFileReadRequest, ModelFileRequest, SetPartTypeRequest } from "./primitiveProtocol.js";
import type { PaintPress } from "./platerPaint.js";
import type { ConfigRuleWorkerRequest } from "./configRuleProtocol.js";
import type {
  FlowRateCalibrationRequest,
  PressureAdvanceCalibrationRequest,
  TemperatureCalibrationRequest,
} from "./calibrationProtocol.js";
import type { MeasureWorkerRequest } from "./measureProtocol.js";
import type { PlaterFixModelRequest } from "./fixModelProtocol.js";
import type { ProcessSettingsClipboard } from "./types.js";
import type { PlaterMeshBooleanRequest } from "./meshBooleanProtocol.js";
import type { PlaterApplySimplifiedMeshRequest } from "./simplifyProtocol.js";
import type { WorkerRequestHead } from "./protocolCatalog.js";
import type { CutPlaneRequest } from "./cutPlaneProtocol.js";
import type { TextureImportRepairDecision, TextureImportResource } from "./textureImportProtocol.js";
import type { SliceHandOver } from "./sliceHandover.js";

export type { ClipboardEdit } from "./clipboardProtocol.js";
export type { CutArgs, CutEdit } from "./cutProtocol.js";
export type {
  CutConnector,
  CutConnectorValidation,
  CutGrooveMetrics,
  CutConnectorShape,
  CutConnectorStyle,
  CutConnectorType,
  CutFrame,
  CutPlaneCutLine,
  CutPlaneDragMove,
  CutPlaneDragRotate,
  CutPlaneRequest,
  CutPlaneResponse,
  CutPlaneState,
} from "./cutPlaneProtocol.js";
export type { PlaterAlignEdit } from "./alignProtocol.js";
export type { LayerRangesEdit } from "./layerRangesProtocol.js";
export type { DropEdit } from "./dropProtocol.js";
export type { PlaterEdit } from "./protocolEdits.js";
export type WorkerRequest =
  | WorkerRequestHead
  | {
      id: number;
      kind: "textureImportLoad";
      handleId: number;
      input: Uint8Array;
      filename: string;
      resources: readonly TextureImportResource[];
    }
  | {
      id: number;
      kind: "textureImportCompute";
      handleId: number;
      targetColors: number;
      smoothLevel: number;
      repairDecision: TextureImportRepairDecision;
      cancel?: Int32Array;
    }
  | { id: number; kind: "textureImportMatch"; handleId: number; existing: string; autoMerge: boolean }
  | { id: number; kind: "textureImportRetarget"; handleId: number; cluster: number; filament: number }
  | {
      id: number;
      kind: "textureImportPreview";
      handleId: number;
      previewKind: "original" | "painted";
    }
  | { id: number; kind: "textureImportClose"; handleId: number }
  | {
      id: number;
      kind: "platerApplyTexturedImport";
      sessionId: number;
      object: number;
      textureHandle: number;
    }
  | TemperatureCalibrationRequest
  | PressureAdvanceCalibrationRequest
  | { id: number; kind: "bedShapeCreate"; points: string; texture: string; model: string }
  | { id: number; kind: "bedShapeRequest"; sessionId: number; op: string; a: string; b: string }
  | { id: number; kind: "bedShapeLoadStl"; sessionId: number; filename: string; input: Uint8Array }
  | { id: number; kind: "bedShapeClose"; sessionId: number }
  | { id: number; kind: "parsePresetImport"; inputs: Uint8Array[]; names: string[] }
  | {
      id: number;
      kind: "catalogBedAssets";
      catalogId: number;
      name: string;
      edits: string;
      bedType: string;
    }
  | { id: number; kind: "catalogPresetExportChoices"; catalogId: number }
  | {
      id: number;
      kind: "catalogExportPresetBundle";
      catalogId: number;
      request: { kind: string; selected: string[]; localTime: string };
      bedFiles: { name: string; bytes: Uint8Array }[];
    }
  | {
      id: number;
      kind: "platerCutSection";
      sessionId: number;
      fill: boolean;
      fromBelow: boolean;
      token: number;
    }
  | {
      id: number;
      kind: "platerCutGroovePreview";
      sessionId: number;
      frame: import("./cutPlaneProtocol.js").CutFrame;
      groove: import("./publicExports.js").CutGroove;
      token: number;
    }
  | {
      id: number;
      kind: "platerSectionCaps";
      sessionId: number;
      normal: [number, number, number];
      ratio: number;
      toolpathBox?: [number, number, number, number, number, number];
      token: number;
    }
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
  | {
      id: number;
      kind: "platerCreateFromModelFiles";
      sessionId: number;
      inputs: Uint8Array[];
      batch: string;
    }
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
  | FlowRateCalibrationRequest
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
  | {
      id: number;
      kind: "platerSelectionGeometry";
      sessionId: number;
      keys: number[];
      coordinates: CoordinateType;
    }
  | { id: number; kind: "platerSinkingContours"; sessionId: number }
  | { id: number; kind: "platerTakeCalibrationEdits"; sessionId: number }
  | { id: number; kind: "platerTakeCalibrationNotices"; sessionId: number }
  | { id: number; kind: "platerPrimitiveSizeFields"; sessionId: number; shape: PrimitiveShape }
  | SetPartTypeRequest
  | ModelFileRequest
  | PlaterApplySimplifiedMeshRequest
  | {
      id: number;
      kind: "platerLayOnFacePlanes";
      sessionId: number;
      object: number;
      instance: number;
    }
  | { id: number; kind: "platerListDropTargets"; sessionId: number; object: number; volume?: number }
  | { id: number; kind: "platerInvalidValues"; sessionId: number }
  | BrimEarsWorkerRequest
  | { id: number; kind: "platerUsesPlateName"; sessionId: number }
  | { id: number; kind: "platerCanSetInstanceToObject"; sessionId: number; object: number }
  | {
      id: number;
      kind: "platerPlateTicks";
      sessionId: number;
      plate: number;
      settings?: { overrides: string } | { catalog: string | number; selection: string; options: string };
    }
  | {
      id: number;
      kind: "platerPlateImexModes";
      sessionId: number;
      settings?: { overrides: string } | { catalog: string | number; selection: string; options: string };
    }
  | {
      id: number;
      kind: "platerCopyProcessSettings";
      sessionId: number;
      object: number;
      volume: number | null;
    }
  | {
      id: number;
      kind: "platerPasteProcessSettings";
      sessionId: number;
      targets: readonly (readonly [number, number | null])[];
      clipboard: ProcessSettingsClipboard;
      catalog: string | number;
      selection: string;
      options: string;
    }
  | {
      id: number;
      kind: "platerEdit";
      sessionId: number;
      edit: PlaterEdit;
      globalOverrides?: Record<string, string | string[]>;
    }
  | PlaterFixModelRequest
  | CutPlaneRequest
  | PlaterMeshBooleanRequest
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
      cancel?: SharedArrayBuffer;
      sessionId: number;
      plate: number | undefined;
      overrides: string;
      allowMixTemp?: boolean;
    }
  | {
      id: number;
      kind: "platerSliceWithProfiles";
      cancel?: SharedArrayBuffer;
      sessionId: number;
      plate: number | undefined;
      catalog: string | number;
      selection: string;
      options: string;
    }
  | { id: number; kind: "platerSourceFilename"; sessionId: number }
  | {
      id: number;
      kind: "platerSelectionCatalogJson";
      sessionId: number;
      catalog: string | number;
      selection: string;
    }
  | { id: number; kind: "platerEnableSliceHandOver"; sessionId: number }
  | {
      id: number;
      kind: "platerAcceptSliceHandOver";
      sessionId: number;
      plate: number;
      handover: SliceHandOver;
    }
  | {
      id: number;
      kind: "platerSliceHandOver";
      cancel?: SharedArrayBuffer;
      sessionId: number;
      plate: number | undefined;
      overrides: string;
      allowMixTemp?: boolean;
    }
  | {
      id: number;
      kind: "platerSliceWithProfilesHandOver";
      cancel?: SharedArrayBuffer;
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
  | {
      id: number;
      kind: "platerExportDrc";
      sessionId: number;
      targetsJson: string | null;
      selectionJson: string | null;
      multiDrcs: boolean;
      bits: number;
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
  | { id: number; kind: "customGcodePlaceholders"; key: string }
  | { id: number; kind: "customGcodeOptionPlaceholders"; keys: string }
  | { id: number; kind: "customGcodePresetOptionKeys"; presetKind: "process" | "filament" | "machine" }
  | { id: number; kind: "customGcodeFullConfigDefaultKeys" }
  | {
      id: number;
      kind: "insertCustomGcodePlaceholder";
      text: string;
      cursor: number;
      value: string;
    }
  | { id: number; kind: "customGcodeWarning"; title: string; gcode: string; isBbl: boolean }
  | { id: number; kind: "imexModeTable"; request: string }
  | { id: number; kind: "imexModeTableAction"; table: string; action: string }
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
      kind: "validateWithProfiles";
      input: Uint8Array;
      filename: string;
      catalog: string | number;
      selection: string;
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
  | {
      id: number;
      kind: "platerApplyConfigChange";
      sessionId: number;
      catalog: string | number;
      selection: string;
      options: string;
    }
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
  | GeometryFileReadRequest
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
      kind: "platerValidateWithProfiles";
      sessionId: number;
      plate: number | undefined;
      catalog: string | number;
      selection: string;
      options: string;
      allowMixTemp?: boolean;
    }
  | { id: number; kind: "canExportToolpaths" }
  | { id: number; kind: "exportToolpathsObj"; filename: string }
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
  | { id: number; kind: "platerTextVolumeSettings"; sessionId: number; object: number; volume: number }
  | { id: number; kind: "platerTextFontMetadata"; sessionId: number; path: string; collection: number }
  | { id: number; kind: "platerTextMissingGlyphs"; sessionId: number; path: string; collection: number; text: string }
  | { id: number; kind: "platerSvgVolumeSettings"; sessionId: number; object: number; volume: number }
  | { id: number; kind: "platerSvgVolumeFile"; sessionId: number; object: number; volume: number }
  | MeasureWorkerRequest;
export type { RequestBody, WorkerResponse } from "./workerMessages.js";
