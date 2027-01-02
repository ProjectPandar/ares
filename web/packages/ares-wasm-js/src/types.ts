import type { FilamentSlotState } from "./amsSync.js";
import type { FilamentSlots } from "./filamentSlots.js";
import type { PresetCatalog } from "./presetCatalog.js";

export type { AresSlicerOptions, DirectProjectSliceOptions } from "./slicerOptions.js";
export * from "./typesPresets.js";

export interface StlFile {
  name: string;
  bytes: Uint8Array;
}

export interface StlImportOptions {
  asMultipart: boolean;
  autoDrop: boolean;
}

/** The named model-file formats `Model::read_from_file` loads. */
export type ModelFileFormat = "stl" | "oltp" | "obj" | "glb" | "amf" | "drc" | "3mf" | "step";

/** The scaling answer to the "Object too small" question. */
export type ModelUnitScale = "meters" | "inches";

/** Typed facts `readModelFile` reports; the app formats the window strings. */
export interface ModelFileInfo {
  format: ModelFileFormat;
  objectNames: string[];
  useInches: boolean;
  zeroVolumeRemoved: number;
  unitHint: ModelUnitScale | null;
  multipart: boolean;
  colorsDropped: boolean;
  mustNotCenter: boolean;
}

/** One member of an opened ZIP archive listing (`FileArchiveDialog`). */
export interface ZipArchiveEntry {
  index: number;
  name: string;
  size: number;
}

/** Answers to the model-file questions (`Plater.cpp:9908-9964`). */
export interface ModelFileDecisions {
  unitScale?: ModelUnitScale | null;
  mergeMultipart?: boolean;
}

/** One `Object too large` question (`ModelTooLarge`, `Plater.cpp:10377-10403`). */
export interface GeometryQuestion {
  object: number;
  instance: number;
  ratio: number;
  scaleMesh: boolean;
}

/** A prepared geometry add with its size questions; pass the same object to `addGeometryFiles`. */
export interface PreparedGeometry {
  preparedId: number;
  questions: GeometryQuestion[];
}

/** STEP tessellation and compound-splitting options (`OrcaSlicer/src/libslic3r/Format/STEP.hpp:57-61`). */
export interface CadImportOptions {
  /** Maximum chordal deflection in mm (`0.001`..`0.1`, default `0.003`). */
  linearDeflection: number;
  /** Maximum angular deflection in radians (`0.01`..`1.0`, default `0.5`). */
  angleDeflection: number;
  /** Split compound and compsolid shapes into multiple volumes (default `false`). */
  splitCompound: boolean;
}

/** Ares scene data returned by `loadScene` (GLCanvas3D volumes, 3DBed plate source). */
export type PrimitiveShape = "Cube" | "Cylinder" | "Sphere" | "Cone" | "Disc" | "Torus";

export type PartVolumeType =
  | "ModelPart"
  | "NegativeVolume"
  | "ParameterModifier"
  | "SupportBlocker"
  | "SupportEnforcer"
  | "PreciseSeam"
  | "PreciseSeamCenter"
  | "PreciseSeamLeft"
  | "PreciseSeamRight"
  | "PreciseSeamEnforced"
  | "PreciseSeamBlocked"
  | "PreciseSeamNeutral";

export interface PrimitiveSizeField {
  label: string;
  value: number;
}

export type VolumeType = "ModelPart" | "NegativeVolume" | "ParameterModifier" | "SupportEnforcer" | "SupportBlocker";

/** Column-major 4x4 affine matrix (Three.js `Matrix4.fromArray` order). */
export type Matrix4 = readonly number[];

export interface FilamentTarget {
  object: number;
  volume?: number;
}

/** Window STL export target: object id, optional volume id and instance index. */
export interface WindowStlTarget {
  object: number;
  volume?: number;
  instance?: number;
}

/** `PlaterSession.exportStl` result: bytes (STL or stored ZIP), file names and plater notices. */
export interface WindowStlExportResult {
  bytes: Uint8Array<ArrayBuffer>;
  names: string[];
  notices: string[];
}

/** The four facet-painting channels (`GLGizmoPainterBase` subclasses). */
export type PaintChannel = "color" | "support" | "seam" | "fuzzy";

/** Each channel's painting timestamp, as `ModelVolume::paint_timestamp`. */
export type PaintTimestamps = Record<PaintChannel, number>;

/** Whether any model part of the object has painting on each channel. */
export type PaintedChannels = Record<PaintChannel, boolean>;

/** One whole model instance: `Scene.objects[object].instances[instance]`. */
export type InstanceKey = readonly [number, number];

export type CutPlacementChoice = "keepOrientation" | "placeOnCut" | "flip";
export type CutPlacement = {
  upper?: CutPlacementChoice;
  lower?: CutPlacementChoice;
};
export type CutPlane = number | { center: readonly number[]; rotation: readonly number[] };

export interface LayOnFacePlane {
  /** Plane-frame xyz triples, before native display shrink/rounding. */
  outline: number[];
  normal: [number, number, number];
  /** Column-major rotation that maps the candidate normal to +Z. */
  toPlaneFrame: Matrix4;
  area: number;
}

export interface SceneVolume {
  filament: number | null;
  effectiveFilament: number;
  id: number;
  name: string;
  type: VolumeType;
  matrix: Matrix4;
  vertexOffset: number;
  vertexCount: number;
  indexOffset: number;
  indexCount: number;
  /** `ModelVolume::is_splittable`: the mesh holds a second disconnected patch. */
  splittable: boolean;
  /** The painting's timestamp per channel: 0 unpainted as loaded, and a new value each time that channel changes. */
  paintTimestamps: PaintTimestamps;
  /** The part tab's keys the volume holds, Orca-serialized (`ModelVolume::config`). */
  options?: Record<string, string>;
  /** `ModelVolume::is_precise_seam` subtype wire name. */
  preciseSeam?: string;
  isText?: boolean;
  isSvg?: boolean;
  /** `TriangleMeshStats::open_edges` (non-manifold edges). */
  openEdges: number;
  /** Sum of `TriangleMeshStats::repaired_errors` counters (saved/imported diagnostics). */
  repairedErrors: number;
  /** `get_warning_icon_name`: `obj_warning` icon shown. */
  warning: boolean;
  /** `get_mesh_errors_info` icon tooltip, exact 2.5.5 text. */
  warningTooltip: string;
  /** `get_mesh_errors_info(sidebar_info)` text inside `<Error>`. */
  infoErrors: string;
  /** `GLVolume::partly_inside` for this object part on the current plate. */
  partlyInside?: boolean;
}

export interface SinkingContour {
  object: number;
  volume: number;
  instance: number;
  vertices: Float32Array;
}

export interface SceneInstance {
  /** `[object_id, instance_id, loaded_label_id]` plate identity. */
  id: [number, number, number];
  /** The instance's identify_id in saved projects, exports, pick pictures and G-code labels. */
  identifyId?: number;
  printable: boolean;
  auto_drop: boolean;
  matrix: Matrix4;
  /** `GLVolume::partly_inside` per volume of the object for this instance. */
  partlyInside?: boolean[];
}

export interface LayerConfigRange {
  minZ: number;
  maxZ: number;
  options: Record<string, string>;
}

export interface SceneObject {
  filament: number | null;
  enableSupport?: boolean | null;
  /** The object tab's keys the object holds, Orca-serialized (`ModelObject::config`). */
  options?: Record<string, string>;
  /** `ModelObject::layer_config_ranges`, in model order. */
  layerConfigRanges?: LayerConfigRange[];
  id: number;
  name: string;
  volumes: SceneVolume[];
  instances: SceneInstance[];
  /** Color Painting's used filaments: model part base filaments and painted ones (`update_used_filaments`). */
  usedFilaments: number[];
  /** `ModelObject::is_*_painted` per paint channel. */
  painted: PaintedChannels;
  /** `ModelObject::is_cut`: valid cut information is attached. */
  isCut?: boolean;
  /** `ModelObject::has_connectors`: cut connector information is present. */
  hasCutConnectors?: boolean;
  /** Core says this loaded object has one volume with at least 1,000,000 triangles. */
  simplifySuggestion?: boolean;
  /** `ModelObject::layer_height_profile` has more than four values. */
  hasVariableLayer?: boolean;
  /** `Plater::layers_height_allowed()`: the first instance's model parts reach above the bed. */
  layerHeightAllowed?: boolean;
  /** Object-level `get_object_stl_stats` health (all volumes summed). */
  openEdges: number;
  repairedErrors: number;
  warning: boolean;
  warningTooltip: string;
  infoErrors: string;
}

export interface ScenePlate {
  id: number;
  /** `PartPlate::get_plate_name`; empty when unset. */
  name?: string;
  /** The plate's own `bed_type` metadata, else undefined (project bed type). */
  bedType?: string;
  /** The plate's origin in the plater scene (`PartPlateList` grid); plater session scenes only. */
  origin?: [number, number];
  /** Whether the plate is locked (`PartPlate::is_locked`); plater session scenes only. */
  locked?: boolean;
  /** `PartPlate::has_plate_settings`: bed type, print sequence, filament sequences or spiral mode is set. */
  hasPlateSettings?: boolean;
  instances: [number, number, number][];
  /** Instances on the plate that are outside it (`instance_outside_set`); plater session scenes only. */
  outside?: [number, number, number][];
}

export interface ProcessSettingsClipboard {
  kind: "object" | "volume";
  options: Record<string, string>;
}

/** A plater session's instance matrices and plates after an edit: its `Scene` without meshes. */
export interface PlaterLayout {
  filamentSlots: FilamentSlots;
  /** Notices for objects moved onto a spiral plate (`ConfigManipulation.cpp:1449-1467`). */
  spiralVaseNotices?: SpiralVaseNotice[];
  /** Prime-tower relocation notices (`GLCanvas3D.cpp:3647-3661`), taken once per move. */
  wipeTowerNotices?: WipeTowerNotice[];
  /** Arrange/orient warnings (`BBLPlateInfo`), taken once per job. */
  plateInfoNotices?: string[];
  filamentSettings?: OptionMap;
  /** The current plate's `plate_keys` values as config tokens (`Tab.cpp:148, 3853-3856`). */
  plateRuleValues?: Record<string, string>;
  /**
   * Per scene object in model order, by `SceneObject.id`. An arrange sorts the model's objects
   * (`PartPlateList::rebuild_plates_after_arrangement`), so this order can differ from the scene's.
   */
  objects: (Pick<
    SceneObject,
    | "id"
    | "filament"
    | "instances"
    | "enableSupport"
    | "usedFilaments"
    | "painted"
    | "options"
    | "layerConfigRanges"
    | "hasVariableLayer"
    | "layerHeightAllowed"
  > & {
    volumes: Pick<
      SceneVolume,
      "id" | "filament" | "effectiveFilament" | "paintTimestamps" | "matrix" | "options" | "partlyInside"
    >[];
  })[];
  plates: ScenePlate[];
  /** `[wipe_tower_x, wipe_tower_y]` of the project config: the prime tower position per plate. */
  wipeTower: [number[], number[]];
  /** The current plate's `print_volume` and per-volume partly-inside flags. */
  printVolume: ScenePrintVolume;
  supportNormalZ: number;
}

/** `print_volume` (`GLCanvas3D.cpp:9719-9745`): type 0 rectangle, 1 circle, 2 custom/off. */
export interface ScenePrintVolume {
  type: 0 | 1 | 2;
  /** Rectangle [min.x, min.y, max.x, max.y] or circle [center.x, center.y, radius, 0]. */
  xyData: [number, number, number, number];
  /** [min z, max z]. */
  zData: [number, number];
  /** First two `extruder_printable_height` values, when at least two exist. */
  extruderPrintableHeights?: [number, number] | null;
}

export interface PlateSpiralMode {
  choice: "same" | "enable" | "disable";
  effective: boolean;
  /** The spiral-mode notice text, including the I3 suffix when the printer is I3. */
  notice: string;
}

export interface SpiralVaseNotice {
  objectId: number;
  objectIndex: number;
  objectName: string;
  text: string;
}

export interface WipeTowerNotice {
  plate: number;
  overlapsObjects: boolean;
  level: "regular" | "warning";
  text: string;
}

export type LayerHeightProfileEdit =
  | { op: "adaptive"; quality: number }
  | { op: "smooth"; radius: number; keepMin: boolean }
  | { op: "reset" }
  | { op: "brushStart" }
  | {
      op: "brushStamp";
      action: "increase" | "decrease" | "reduce" | "smooth";
      z: number;
      bandWidth: number;
    }
  | { op: "brushAccept" }
  | { op: "brushDiscard" };

export interface LayerHeightProfileEditResult {
  profile: Float64Array<ArrayBuffer>;
  hasVariableLayer: boolean;
}

export type LayerHeightProfileSettings =
  Record<string, string | string[]> | [PresetCatalog, ProfileSelection | ProjectPresetSelection, ProfileSliceOptions];

/** The same two settings shapes for the slider's profile-dependent tooltip scripts. */
export type PlateTicksSettings = LayerHeightProfileSettings;

/** The printer preset's `imex_viz_theme`. */
export type ImexVizTheme = "standard" | "deuteranopia" | "tritanopia" | "high_contrast";

/** One IMEX zone rectangle in bed/world millimetres (`PartPlate::calc_imex_zones`). */
export interface ImexRect {
  min: [number, number];
  max: [number, number];
}

/** One plate's visual IMEX zone rectangles (`PartPlate.cpp:672-740`). */
export interface PlateImexZones {
  copy: ImexRect[];
  mirror: ImexRect[];
  collision: ImexRect[];
  margin: ImexRect[];
}

/** One secondary head drawn as a ghost: its colour slot and column-major head transform. */
export interface PlateImexGhost {
  head: number;
  /** 1-based filament slot for the colour, `null` for the unprintable colour. */
  filament: number | null;
  /** Column-major 4x4 `imex_head_transform`, before the live instance matrix. */
  transform: number[];
}

/** One plate's IDEX/IQEX state from the edited printer/process presets. */
export interface PlateImexState {
  stored: string;
  effective: string;
  kind: "primary" | "copy" | "mirror" | "custom";
  conflict: boolean;
  /** Head (0-based) -> 1-based filament slot (`PartPlate::get_imex_head_filament_map`). */
  headFilamentMap: Record<string, number>;
  /** Zone rectangles in world millimetres, from `compute_imex_zone_layout`. */
  zones: PlateImexZones;
  /** Secondary heads to draw as ghosts (`calc_imex_ghosts`). */
  ghosts: PlateImexGhost[];
}

/** `Plater::select_plate_by_hover_id`'s IMEX query answer. */
export interface PlateImexModes {
  isImex: boolean;
  choices: string[];
  /** Physical head (0-based) -> its 1-based routed filament slots (`effective_physical_extruder_map`). */
  headFilaments: Record<string, number[]>;
  /** Printer preset's `imex_viz_theme`. */
  vizTheme: ImexVizTheme;
  plates: PlateImexState[];
}

export type PlateImexModesSettings = LayerHeightProfileSettings;

/**
 * One Scale or Size field edit (`GizmoObjectManipulation`): the axis, its new value (percent or
 * millimetres) and the panel's uniform toggle, which applies the edited axis's factor to all three.
 */
export interface ScaleEdit {
  axis: 0 | 1 | 2;
  value: number;
  uniform: boolean;
}

/** `Selection::EMode`: how a selection transform interprets its volume keys. */
export type SelectionMode = "instance" | "volume";

/** A selected volume key `(object, part, instance)` in the original volume order. */
export type SelectionVolumeKey = readonly [object: number, volume: number, instance: number];

/** One `PlaterSession::transform_selection` operation (`Selection::translate` / `rotate` / `scale_and_translate`). */
export type SelectionTransformOperation =
  | {
      kind: "translate";
      displacement: [number, number, number];
      coordinates?: CoordinateType;
    }
  | { kind: "rotate"; radians: [number, number, number] }
  | {
      kind: "scale";
      factor: [number, number, number];
      coordinates?: CoordinateType;
      absolute?: boolean;
    };

/** The world-space selection box and bounding sphere (`Selection::get_bounding_box` / `get_bounding_sphere`). */
export interface SelectionGeometry {
  center: [number, number, number];
  size: [number, number, number];
  sphereCenter: [number, number, number];
  sphereRadius: number;
  axes: [[number, number, number], [number, number, number], [number, number, number]];
  moveAxes: [[number, number, number], [number, number, number], [number, number, number]][];
}

/** `ECoordinatesType` (`GUI_Geometry.hpp:7`) choices the web sends for one whole copy. */
export type CoordinateType = "world" | "object";

/** The Scale (percent) and Size (mm) fields of one instance in `world` or `object` coordinates. */
export interface ScaleAndSize {
  scale: [number, number, number];
  size: [number, number, number];
}

/** The handle frame and Object move axes of one copy (`Selection.cpp:1126-1200`, `Geometry.cpp:431-464`). */
export interface InstanceFrame {
  center: [number, number, number];
  pivot: [number, number, number];
  size: [number, number, number];
  axes: [[number, number, number], [number, number, number], [number, number, number]];
  moveAxes: [[number, number, number], [number, number, number], [number, number, number]];
}

/** The arrange settings popup (`GLCanvas3D::ArrangeSettings`); `distance` 0 spaces items automatically. */
export interface ArrangeSettings {
  /** mm. */
  distance: number;
  enableRotation: boolean;
  allowMultiMaterialsOnSamePlate: boolean;
  avoidExtrusionCaliRegion: boolean;
  alignToYAxis: boolean;
}

export interface ArrangeSettingsModel {
  /** The settings after "Reset" and a printer change. */
  defaults: ArrangeSettings;
  /** The app-config postfix the settings belong to, by the global print sequence. */
  key: "_fff" | "_fff_seq_print";
  /** Whether the popup offers "Avoid extrusion calibration region". */
  showsCalibrationRegion: boolean;
}

/** OrcaSlicer option values keyed by config key, as serialized by ares-core. */
export type OptionMap = Record<string, unknown>;

/** Object tab, part tab and height range tab key scopes (`TabPrintModel::has_key`). */
export interface OptionScopes {
  object: string[];
  part: string[];
  heightRange: string[];
}

export interface ProjectSettings {
  printer: OptionMap;
  process: OptionMap;
  filament: OptionMap;
  project: OptionMap;
}

/** Preset edits returned once by calibration preparation for the browser drafts. */
export interface CalibrationPresetEdits {
  printer?: { name: string; values: OptionMap };
  process?: { name: string; values: OptionMap };
  filament?: { name: string; values: OptionMap };
}

export interface Scene {
  format: "3mf" | "stl" | "step" | "obj" | "glb" | "amf" | "drc";
  objects: SceneObject[];
  plates: ScenePlate[];
  /** A plater session's tower positions (`PlaterLayout.wipeTower`) once an edit returned them. */
  wipeTower?: [number[], number[]];
  /** The current plate's `plate_keys` values as config tokens (`Tab.cpp:148, 3853-3856`). */
  plateRuleValues?: Record<string, string>;
  /** The current plate's `print_volume` (`GLCanvas3D.cpp:9719-9745`). */
  printVolume?: ScenePrintVolume;
  supportNormalZ?: number;
  settings: ProjectSettings | null;
  /** Embedded 3MF settings replaced during load, omitted when none were replaced. */
  substitutedSettings?: { key: string; oldValue: string; newValue: string }[];
  filamentSlots?: FilamentSlots;
  filamentSettings?: OptionMap;
  /** xyz triples for every volume, addressed by `vertexOffset`. */
  positions: Float32Array<ArrayBuffer>;
  /** Triangle indices relative to each volume's `vertexOffset`. */
  indices: Uint32Array<ArrayBuffer>;
}

/** The Flushing volumes dialog's data (`WipingDialog::BuildTableObjStr`, WipeTowerDialog.cpp:335-401). */
export interface FlushingVolumes {
  /** The physical slots' primary colours, in table order. */
  colours: string[];
  /** One table per nozzle: the stored volumes before the multiplier, and the "Re-calculate" defaults. */
  nozzles: {
    matrix: number[];
    defaults: number[];
    multiplier: number;
    minVolume: number;
    maxVolume: number;
  }[];
  /** `is_flush_config_modified` (WipeTowerDialog.cpp:239-271), the button's warning. */
  modified: boolean;
  /** The slots `export_selections` stores for the printer (PresetBundle.cpp:4485-4560). */
  stored: FilamentSlotState;
}

export type FlushData = Pick<FilamentSlotState, "flush_volumes_matrix" | "flush_volumes_vector" | "flush_multiplier">;

/** How the dialog's data is composed: as `saveProject` with `overrides`, or as `saveProjectWithProfiles`. */
export type FlushingVolumesRoute<Catalog = number> =
  | { overrides: Record<string, string | string[]> }
  | {
      catalog: string | Catalog;
      selection: ProfileSelection | ProjectPresetSelection;
      options: ProfileSliceOptions;
    };

/** Selected preset names (`ProfileSelection`); filament order is the extruder order. */
export interface ProfileSelection {
  machine: string;
  process: string;
  filaments: string[];
}

/**
 * The presets the plater selects when it opens the project: `PresetBundle::load_config_model` with
 * `LoadAndSelect::Always` (Plater.cpp:9622, PresetBundle.cpp:6158-6430) loads the project config into
 * the catalog's collections and selects an existing or project-local preset for each.
 */
export interface ProjectPresetSelection {
  from_project: true;
  load_and_select: "always";
}

/** A status of a running slice (`PrintBase::SlicingStatus`): its progress and the current stage. */
export interface SlicingStatus {
  percent: number;
  text: string;
}

export interface ProfileSliceOptions {
  /** 3MF `plater_id`; STL input has no plates. */
  plate?: number;
  /** Seed of the per-slice random streams (fuzzy skin, templates); the caller chooses it. */
  seed: number;
  /** Render configured G-code thumbnails for this slice. */
  render_thumbnails?: boolean;
  /**
   * User edits applied after the selected presets, by option key: a `ConfigOption::serialize()`
   * string from `encodeConfigValues`, or one string per element of a vector option.
   */
  overrides?: Record<string, string | string[]>;
  /** Draft edits of a named preset, applied to its resolved config before slots compose. */
  preset_edits?: {
    kind: "filament" | "process" | "machine";
    name: string;
    overrides: Record<string, string | string[]>;
  }[];
  /**
   * `"center"` centers the model on the bed center (the `printable_area` bounding-box center) and
   * drops it to the bed, like the OrcaSlicer CLI's `--center`; `"none"` (default) slices it where it is.
   */
  placement?: "none" | "center";
  /** `Print::set_check_multi_filaments_compatibility(!allow)` (`Print.hpp:1360`). */
  allow_mix_temp?: boolean;
  /** Aborts this slice; the call rejects with the signal's reason. Requires a cross-origin isolated page (`SharedArrayBuffer`). */
  signal?: AbortSignal;
}

/** Options of one 3MF import; `installed_filaments` is an import argument, not a slice option. */
export interface ImportThreeMfOptions extends ProfileSliceOptions {
  /** Installed filament names passed to a published-project open (`PresetBundle::load_installed_filaments`). */
  installed_filaments?: string[];
}

/** A picked Measure feature's display label and world-space geometry. */
export type Vec3 = [number, number, number];

export interface MeasureFeatureView {
  type: number;
  sourceType: number;
  label: string;
  isCenter: boolean;
  p1: [number, number, number] | null;
  p2: [number, number, number] | null;
  p3: [number, number, number] | null;
  normal: [number, number, number] | null;
  radius: number | null;
  center: [number, number, number] | null;
  outline: [number, number, number][][] | null;
  triangles: [Vec3, Vec3, Vec3][] | null;
  sourceFeature: MeasureFeatureView | null;
}

export interface MeasureDistanceDimension {
  from: Vec3;
  to: Vec3;
  value: number;
  label: string;
  isInches: boolean;
  canEditScale: boolean;
}

export interface MeasureAngleDimension {
  center: Vec3;
  e1: [Vec3, Vec3];
  e2: [Vec3, Vec3];
  radius: number;
  radians: number;
  coplanar: boolean;
  label: string;
}

export interface MeasureDimension {
  distance: MeasureDistanceDimension | null;
  angle: MeasureAngleDimension | null;
  xyz: Vec3 | null;
}

export interface MeasureRow {
  label: string;
  value: string;
}

/** Flags of the Assembly face-face actions. */
export interface MeasureAssemblyAction {
  canSetToParallel: boolean;
  canSetToCenterCoincidence: boolean;
  hasParallelDistance: boolean;
  canAroundCenterOfFaces: boolean;
}

/** The Measure/Assemble tool window's selection and distance/angle table. */
export interface MeasureState {
  selection: [MeasureFeatureView | null, MeasureFeatureView | null];
  rows: MeasureRow[];
  canSetXyzDistance: boolean;
  xyzEnabled: [boolean, boolean, boolean];
  useInches: boolean;
  units: string;
  dimension: MeasureDimension;
  bufferedDistance: Vec3 | null;
  canEditScale: boolean;
  hitVolumes: number;
  showResetTip: boolean;
  tool: "measure" | "assemble";
  assemblyMode: "face" | "point";
  tip: string;
  captions: [string, string];
  warnings: string[];
  sameModelObject: boolean;
  parallelDistance: number;
  assemblyAction: MeasureAssemblyAction | null;
}

export interface PlatePictures {
  /** 1-based plate ids in the order their view sets appear in `pixels`. */
  plates: number[];
  pixels: Uint8Array<ArrayBuffer>;
}

/** One value of an opened preset's dirty options (`OpenedValue`). */
export type OpenedPresetValue = string | (string | null)[];

/** One preset selected when a project opens (`OpenedPreset`). */
export interface OpenedPreset {
  name: string;
  dirty: boolean;
  dirty_options: string[];
  values: Record<string, OpenedPresetValue>;
  origin: "system" | "project_embedded" | "external" | "user";
  inherits: string | null;
  colour: string | null;
  compatible: boolean;
}

/** One project-local preset document returned at open. */
export interface OpenedPresetDocument {
  kind: "machine" | "process" | "filament";
  name: string;
  origin: "system" | "project_embedded" | "external" | "user";
  document: string;
}

/** `PresetBundle::load_config_model`'s selected presets (`OpenedPresets`). */
export interface OpenedPresets {
  printer: OpenedPreset;
  process: OpenedPreset;
  filaments: OpenedPreset[];
  project_presets: { name: string; kind: "machine" | "process" | "filament"; parent: string | null }[];
  documents: OpenedPresetDocument[];
  slots: FilamentSlotState;
}

/** One material entry of a published project (`PublishedMaterialEntry`). */
export interface PublishedMaterialEntry {
  filament_type: string;
  filament_vendor: string;
  filament_id: string;
  setting_id: string;
  preset_name: string;
  slot: number;
  keys: string[];
  full: boolean;
  full_keys: string[];
  publish_type: boolean;
  publish_type_value: string;
  publish_color: boolean;
  color: string;
}

/** The opened published-project report (`PublishedOpenReport`). */
export interface PublishedOpenReport {
  pending_published_keys: string[];
  pending_material_keys: PublishedMaterialEntry[];
  pending_legacy_process: boolean;
  skipped_keys: string[];
  material_replacements: string[];
  mixed_slot_relocations: Record<string, number>;
  notifications: string[];
}

/** One cut island of a volume by the section plane. */
export interface SectionIsland {
  outline: [number, number][];
  holes: [number, number][][];
  triangles: [[number, number, number], [number, number, number], [number, number, number]][];
}

/** Worker-side `MeshClipper::recalculate_triangles` result. */
export interface SectionCut {
  matrix: number[];
  islands: SectionIsland[];
}
