export * from "./toolpaths.js";
export { sliceAll, type SliceAllAnswer, type SliceAllOptions, type SliceAllRequest } from "./slicePool.js";
export type { CenterOfMassMarkers } from "./centerOfMass.js";
export { ProjectSliceSession, type ProjectSessionSliceResult } from "./projectSliceSession.js";
export { PlaterSession } from "./platerSession.js";
export { PlaterGroupingMethods, type PlateFilamentGrouping } from "./platerGrouping.js";
export { PlaterPaintMethods, type PaintedFacets, type PaintPress, type PaintStepResult } from "./platerPaint.js";
export type {
  BrimEarEntry,
  BrimEarExPolygon,
  BrimEarsOperation,
  BrimEarsResponse,
  BrimEarsView,
} from "./brimEarsProtocol.js";
export { PlaterSequenceMethods, type LayerSequence, type PlateFilamentSequences } from "./platerSequences.js";
export { PlaterSpiralVaseMethods } from "./platerSpiralVase.js";
export { PresetCatalog } from "./presetCatalog.js";
export type {
  CloneFilamentPresetsRequest,
  CloneFilamentPresetsResult,
  ClonePresetsResult,
  CreatePrinterPresetsRequest,
  CustomFilament,
  GeneratedPreset,
  PrinterCreateChoice,
  PrinterCreateChoices,
  PrinterCreateInput,
  PrinterCreateOptions,
  PrinterCreatePlan,
  PrinterPage2Choices,
  PrinterPage2Model,
  PrinterPage2Presets,
  FilamentBaseChoice,
  FilamentCloneRow,
  FilamentCloneRowResult,
  FilamentCreateChoices,
  FilamentCreateInput,
  FilamentCreatePlan,
  PrinterFilamentChoice,
  PrinterPresetRow,
  PresetChangeRow,
  PresetInfo,
  PresetNameCheck,
  PresetSaveOptions,
  PresetTransferResult,
  PresetUnsavedAction,
  ProjectPresetPrompt,
} from "./presetCatalog.js";
export {
  type AmsNoticeCode,
  type AmsSyncProject,
  type AmsSyncMode,
  type AmsSyncRequest,
  type AmsSyncResult,
  type AmsSyncState,
  type AmsTray,
  type AmsTrayMapping,
  type AmsTrayNotice,
  type AmsTrayRef,
  type FilamentSlotState,
  type MixedSlots,
} from "./amsSync.js";
export type { ExtruderSwitchTag, ProcessExtruderSwitch, ProcessExtruderSwitchInput } from "./extruderSwitch.js";
export { DEFAULT_RULE_STATE } from "./configRules.js";
export type * from "./configRules.js";
export type { NozzleCountDialog, NozzleCountState, NozzleVolumeType } from "./nozzleCount.js";
export type { PurgeMode, PurgeModeState } from "./purgeMode.js";
export type * from "./bedShape.js";
export type * from "./configDef.js";
export type * from "./settingsSearch.js";
export type * from "./bedAssets.js";
export type * from "./filamentSlots.js";
export type * from "./layerTicks.js";
export type * from "./objectTable.js";
export type * from "./types.js";
export type * from "./textVolume.js";
export type * from "./svgVolume.js";
export type {
  PresetExportArchive,
  PresetExportChoices,
  PresetExportKind,
  PresetExportRequest,
  PrinterAssetFile,
} from "./typesPresets.js";
export type { DeleteVolumeRefusal, DeleteVolumeResult, VolumeKey } from "./clipboardProtocol.js";
export type * from "./imexModeTable.js";
export type {
  FixModelOutcome,
  FixModelResult,
  ObjectInfoResult,
  ObjectInfoSelection,
  PlaterFixModelEdit,
} from "./fixModelProtocol.js";
export type {
  CutConnector,
  CutConnectorValidation,
  CutGrooveMetrics,
  CutHalf,
  CutConnectorShape,
  CutConnectorStyle,
  CutConnectorType,
  CutFrame,
  CutPlaneCutLine,
  CutPlaneDragMove,
  CutPlaneDragRotate,
  CutPlaneResponse,
  CutPlaneState,
} from "./cutPlaneProtocol.js";
export type {
  MeshBooleanOperation,
  MeshBooleanOutcome,
  MeshBooleanResult,
  MeshBooleanToolDeletion,
  PlaterMeshBooleanEdit,
} from "./meshBooleanProtocol.js";

/** A centered Dovetail groove. Dimensions and clearances are in millimetres. */
export type CutGroove = {
  /** Depth in mm, from 1 through the sum of the transformed solid extents divided by 9. */
  depth: number;
  /** Width in mm, from 1 through the sum of the transformed solid extents divided by 9. */
  width: number;
  /** Flap angle in degrees, from 30 through 120 inclusive. */
  flapAngleDegrees: number;
  /** Groove angle in degrees, from 0 through 15 inclusive; all four admission lines must hit the solid. */
  grooveAngleDegrees: number;
  /** Depth tolerance in mm, from zero to the smaller of 30% of depth, 1.5 mm, and the sum of solid extents divided by 18. */
  depthTolerance: number;
  /** Width tolerance in mm, from zero to the smaller of 30% of width, 1.5 mm, and the sum of solid extents divided by 18. */
  widthTolerance: number;
  /** Number of grooves, from 1 through 100. Defaults to 1. */
  count?: number;
  /** Distance between adjacent grooves in mm. Defaults to 10. */
  gap?: number;
};

export type CutDowel = {
  center: [number, number];
  radius: number;
  depthPerSide: number;
  radiusTolerance: number;
  heightTolerance: number;
  /** Prism profile. Defaults to "square" for compatibility with existing payloads. */
  shape?: "square" | "circle" | "hexagon" | "triangle";
  /** Rotation around the connector's local Z axis in degrees. Defaults to 0. */
  zAngle?: number;
};

type OneSidedConnectorDimensions = {
  center: [number, number];
  radius: number;
  depth: number;
  radiusTolerance: number;
  heightTolerance: number;
};

export type CutPlug = OneSidedConnectorDimensions & {
  shape: "circle" | "square" | "hexagon" | "triangle";
  style: "prism" | "frustum";
  /** Rotation around the connector's local Z axis in degrees. Defaults to 0. */
  zAngle?: number;
};
export type CutSnap = OneSidedConnectorDimensions & {
  /** Rotation around the connector's local Z axis in degrees. Defaults to 0. */
  zAngle?: number;
  /** Fraction in [0.10, 0.50]. Defaults to 0.30. */
  spaceProportion?: number;
  /** Fraction in [0.05, spaceProportion]. Defaults to 0.15. */
  bulgeProportion?: number;
};
export type CutOneSidedConnector = { kind: "plug"; value: CutPlug } | { kind: "snap"; value: CutSnap };
export type CutConnectorEntry = CutOneSidedConnector | { kind: "dowel"; value: CutDowel };
type OrientedDowelDimensions = Omit<CutDowel, "center" | "shape"> & { center: [number, number, number] };
type OrientedShapedDowel = {
  kind: "dowel";
  value: OrientedDowelDimensions & { shape: "circle" | "hexagon" | "triangle" };
};
export type CutOrientedEntry =
  | {
      kind: "plug";
      value: Omit<OneSidedConnectorDimensions, "center"> & {
        center: [number, number, number];
        shape: "circle" | "square" | "hexagon" | "triangle";
        style: "prism" | "frustum";
        /** Rotation around the connector's local Z axis in degrees. Defaults to 0. */
        zAngle?: number;
      };
    }
  | { kind: "dowel"; value: OrientedDowelDimensions & { shape?: never } }
  | OrientedShapedDowel
  | { kind: "snap"; value: Omit<CutSnap, "center"> & { center: [number, number, number] } };

type OrientedPlugOrDowel = Exclude<CutOrientedEntry, { kind: "snap" }>;
export type CutOrientedConnectorList =
  readonly [OrientedPlugOrDowel, ...OrientedPlugOrDowel[]] | readonly [Extract<CutOrientedEntry, { kind: "snap" }>];

export type * from "./textureImportProtocol.js";
