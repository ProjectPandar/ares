import type {
  ArrangeSettings,
  ArrangeSettingsModel,
  CadImportOptions,
  CompatiblePresets,
  ConfigOptionDef,
  ConfigOverrides,
  CoordinateType,
  FilamentSlotState,
  FlushingVolumes,
  InstanceKey,
  InstalledPrinters,
  NozzleCountState,
  OptionMap,
  OptionScopes,
  ParsedPresetBundle,
  ProjectPresetWarning,
  PublishedMaterialEntry,
  PublishedOpenReport,
  SliceResult,
  PlaterSession,
  SpiralVaseNotice,
  PlateImexModes,
  PlateSliderTicks,
  Scene,
  SelectablePrinter,
  SlicingStatus,
  SlicingWarning,
  WarningTarget,
  ModelFileDecisions,
  ProjectSettings,
  StlFile,
  StlImportOptions,
  WipeTowerNotice,
} from "@ares-slicer/wasm";
import type { LayerHeightOverlay } from "../viewport/layerHeightTexture";
import type { FilamentSelection } from "./filamentAssignment";
import { create } from "zustand";
import type { NoticeDialogState, UnsavedDialogState } from "./unsavedChanges";
import type { ProcessSettingsClipboard } from "@ares-slicer/wasm";
import type { ConfirmDialogState } from "./confirmDialog";
import type { FilamentInfo } from "../sidebar/filamentGroups";
import type { GroupingInput } from "./plateGrouping";
import type { LiveValidationState } from "./liveValidation";
import { type CloudSession, storedConfig } from "./persistence";
import { loadShowCenterOfMass } from "./centerOfMassPersistence";
import { DEFAULT_PREFERENCES, type PreferencesConfig } from "./preferences";
import type { PrinterPanel } from "./printerPanel";
import type { SequenceInput } from "./plateSequences";
import type { TypedSettings } from "./typedSettings";
import type { ModelFilePrompt } from "./modelPrompt";
import type { ModelFileQuestion } from "./modelFilePrompt";
import type { TextureImportDialogState } from "./textureImport";
import type { PrimitivePrompt } from "./primitiveSize";
import type { LayerRangeHint, LayerRangeSelection } from "./layerRanges";
import type { ArchivePrompt } from "./zipArchive";

export type Theme = "dark" | "light";

export interface FixModelNotice {
  id: number;
  level: "info" | "warning";
  message: string;
}

/** Settings visibility of ModeSwitchButton (`comSimple`..`comExpert`). */
export type ViewMode = "simple" | "advanced" | "expert";

/** What the last Copy/Cut put in the clipboard (`ObjectList::m_clipboard` vs Selection clipboard). */
export type ClipboardKind = "none" | "objects" | "ranges";

export type SliceState =
  | { status: "idle" }
  // `progress`: the latest status of the running slice (`Plater::priv::on_slicing_update`).
  | { status: "slicing"; startedAt: number; progress?: SlicingStatus }
  | ({ status: "done"; elapsedMs: number } & SliceResult)
  | { status: "error"; error: string; warnings: SlicingWarning[]; target?: WarningTarget; validation?: boolean };

export type SlicedPlate = Extract<SliceState, { status: "done" }>;
export type SliceErrorState = Extract<SliceState, { status: "error" }>;

export interface OptionJump {
  optionKey: string;
  scope: "process" | "printer" | "filament";
  objectId?: number;
  instanceId?: number;
  /** Settings page title the jump targets (Extruder N for printer nozzles). */
  page?: string;
  token: number;
}

/** A config or model change invalidates every plate's slice result; a running slice finishes. */
export function invalidatedSlices(slice: SliceState): {
  slice: SliceState;
  plateSlices: Record<number, SlicedPlate>;
  plateErrors: Record<number, SliceErrorState>;
} {
  return { slice: slice.status === "slicing" ? slice : { status: "idle" }, plateSlices: {}, plateErrors: {} };
}

/** Layer slider thumb: 0 lower, 1 upper (IMSlider `ssLower` / `ssHigher`). */
export type Thumb = 0 | 1;

/** GCodeViewer visibility state: layer range, hidden roles and options. */
export interface PreviewView {
  /** Inclusive `[bottom, top]` layer indices. */
  layers: [number, number];
  /** Thumb moved by canvas arrow keys and the wheel (IMSlider `m_selection`). */
  selection: Thumb;
  /** One layer mode (IMSlider `m_is_one_layer`) and its saved layer (`m_one_layer_value`). */
  oneLayer: boolean;
  oneLayerValue: number;
  /** Bit `i` hides `EXTRUSION_ROLES[i]`. */
  hiddenRoles: number;
  /** Bit `i` shows `Toolpaths.optionTypes[i]`. */
  visibleOptions: number;
  /** Legend color scheme, one of `Toolpaths.viewTypes` (libvgcode `Settings::view_type`). */
  viewType: string;
}

/** Presets picked outside the project's embedded ones (PresetBundle selections). */
export type ModelFile =
  | { kind: "single"; name: string; bytes: Uint8Array }
  | { kind: "model"; name: string; bytes: Uint8Array; decisions: ModelFileDecisions }
  | {
      kind: "stl-batch";
      name: string;
      files: StlFile[];
      choices: StlImportOptions;
      decisions?: (ModelFileDecisions | undefined)[];
      stepOptions?: (CadImportOptions | undefined)[];
    }
  | { kind: "step"; name: string; bytes: Uint8Array; options: CadImportOptions };

export interface PresetSelection {
  printer: string;
  /** `get_preset_base` of the selected printer, the AppConfig key of its flow types. */
  printerBase?: string;
  process?: string;
  /** Filament preset by slot; unset slots keep the project's. */
  filaments: string[];
  /** PresetBundle's normalized project palette, maps and per-nozzle flush data. */
  filamentProject?: Omit<FilamentSlotState, "filaments">;
  /** `curr_bed_type` of the plate combo; unset when the printer has none. */
  bedType?: string;
  /** `nozzle_volume_type`, `filament_map_mode` and `filament_map` of a dual-nozzle printer. */
  nozzleVolumeTypes?: string[];
  filamentMapMode?: string;
  filamentMap?: string[];
}

export type CompatibleState =
  | { status: "filtering" }
  | { status: "done"; presets: CompatiblePresets; filamentInfo: ReadonlyMap<string, FilamentInfo> }
  | { status: "error"; error: string };

export type CloseProjectAnswer = "save" | "discard" | "cancel";

export interface AppState {
  theme: Theme;
  engine: "loading" | "ready" | "error";
  engineError?: string;
  /** The HardCrash text of a trapped engine, which fails every later call. */
  engineCrash?: string;
  /** `PrintConfigDef` by key, loaded with the engine. */
  configDefs: ReadonlyMap<string, ConfigOptionDef>;
  /** Object, part and height range tab key scopes (`TabPrintModel::has_key`). */
  optionScopes: OptionScopes | null;
  /** Settings mode (GUI_App `get_mode` / `save_mode`). */
  mode: ViewMode;
  /** Last `Field::show_error` message, at the field that raised it. */
  fieldError: { key: string; message: string } | null;
  file: ModelFile | null;
  /** The project's title/name; the opened file name or the Save As name (`FileHistory`). */
  projectName: string | null;
  /** The project's 3MF file stem (`get_project_filename`): null for a new project. */
  projectFile: string | null;
  /** ProjectDirtyStateManager's current dirty flag, for the title `*` and Save enablement. */
  projectDirty: boolean;
  /** The undo stack differs from its saved position (`isUndoStackModified`). */
  undoModified: boolean;
  /** The open `close_with_confirm` prompt and its answer callback. */
  closeProjectPrompt: ((answer: CloseProjectAnswer, remember: boolean) => void) | null;
  /** The open Save As name prompt; null cancels. */
  saveAsPrompt: ((name: string | null) => void) | null;
  presetExportOpen: boolean;
  /** The open `Publish 3MF...` dialog (`Plater::publish_project`). */
  publishDialogOpen: boolean;
  /** The separate failed-export message window (`Plater.cpp:19835,19967,19977`). */
  publishError: string | null;
  /** Recent project copies (metadata; bytes live in IndexedDB). */
  recentFiles: { id: number; filename: string; savedAt: number }[];
  /** Missing recent copy error (`The project is no longer available.`). */
  recentError: string | null;
  scene: Scene | null;
  /** The composed settings of the open plater session, kept beside `scene` for STL/STEP/batch scenes. */
  sessionSettings: ProjectSettings | null;
  /** The editable plater of a loaded 3MF (`Plater` with its `PartPlateList`); STL input has none. */
  plater: PlaterSession | null;
  /** 0-based index of the current plate (`PartPlateList::m_current_plate`). */
  currentPlate: number;
  /** The plater's arrange settings model and the settings in use (`GLCanvas3D::get_arrange_settings`). */
  arrange: { model: ArrangeSettingsModel; settings: ArrangeSettings } | null;
  /** An arrange is running (`Plater::priv::m_arrange_running`). */
  arranging: boolean;
  /** Why the last arrange failed. */
  arrangeError?: string;
  /** An auto-orient job is running (`OrientJob`). */
  orienting: boolean;
  /** Why the last auto-orient failed. */
  orientError?: string;
  /** The latest slice of each plate by index (`PartPlate::m_gcode_result`); `slice` shows the current one. */
  plateSlices: Record<number, SlicedPlate>;
  plateErrors: Record<number, SliceErrorState>;
  /** The Preview plate toolbar's all-plates statistics item is selected (`GLCanvas3D.cpp:10654`). */
  allPlatesStats: boolean;
  optionJump: OptionJump | null;
  /** Each plate's thumbnail (`PartPlate::thumbnail_data`) as a data URL, while there are several plates. */
  plateThumbnails: readonly string[];
  /**
   * The current plate's filament grouping, which the sidebar's panel shows and writes
   * (`refreshPlateGrouping`); null without a plate to target.
   */
  plateGrouping: GroupingInput | null;
  /** Incremented when a plate's grouping is written, to rerun live validation. */
  plateGroupingRevision: number;
  /** `scene.settings` options decoded for typed fields. */
  typedSettings: TypedSettings | null;
  loadingFile: boolean;
  /** The first plater session of a loaded STL is opening (`openStlSession`): the model is loaded once it is placed. */
  openingStlSession: boolean;
  loadError?: string;
  saveError?: string;
  /** Why the last toolpath OBJ export failed. */
  exportError?: string;
  /** The open Object/Part Parameter Table, with its initial object/volume selection. */
  objectTable: { object?: number; volume?: number } | null;
  /** The STEP file awaiting its tessellation parameters (`StepMeshDialog`, Plater.cpp:9817-9824). */
  stepImport: { id: number; name: string; bytes: Uint8Array; add?: boolean; snapshot?: string } | null;
  /** A model-file question awaiting its answer (`Plater.cpp:9908-9964`). */
  modelFilePrompt?: ModelFilePrompt | null;
  /** The open `FileArchiveDialog` prompt and its selection callback. */
  archivePrompt: ArchivePrompt | null;
  /** A single 3MF from File > Import awaiting the project/geometry choice on an occupied plate. */
  pendingImportFile: File | null;
  /** The open project preset warning dialog (`Modified G-code` / `Customized Preset`). */
  projectPresetWarning: ProjectPresetWarning | null;
  /** The spiral-vase notice of objects moved onto a spiral plate (`ConfigManipulation.cpp:1449-1467`). */
  spiralVasePrompt: SpiralVaseNotice[] | null;
  /** The open Simplify Model tool, or null. */
  simplify: import("./simplify").SimplifyToolState | null;
  simplifyMessage: string | null;
  simplifyNotice: { id: number; text: string } | null;
  dismissedSimplifyNotices: number[];
  /** Prime-tower relocation notices (`GLCanvas3D.cpp:3647-3661`). */
  wipeTowerNotices: (WipeTowerNotice & { id: number })[];
  fixModelNotices: FixModelNotice[];
  /** CgalFinished result message (`GUI_ObjectList.cpp:6555-6589`), PrintInfoShort 5 s. */
  cgalFinishedNotice: string | null;
  /** CustomSupportsAndSeamRemovedAfterRepair (`Plater.cpp:22354-22360`), PrintInfo 10 s. */
  paintingRemovedNotice: string | null;
  /** Object shown by `show_object_info` for the load itself, cleared by selection/Escape. */
  objectInfoLoad: number | null;
  /** The open Calibration menu dialog (`MainFrame::run_calibration`). */
  calibrationDialog: "temperature" | "pressureAdvance" | "flowRate" | null;
  /** The warning notification of a loaded project's invalid values (Plater.cpp:9466-9481). */
  loadWarning?: string;
  /** Invalid values found in the 3MF (`Plater.cpp:9466-9481`), an Error notice. */
  invalidValues?: string;
  /** The opened published-project report and pending Publish selection (`Plater.cpp:9150-9262,9656-9690`). */
  publishedOpen: PublishedOpenReport | null;
  /** The Publish dialog selection remembered by the session (`Plater.cpp:19991-20009`). */
  publishedPending: { keys: string[]; material: PublishedMaterialEntry[]; legacy: boolean } | null;
  /** Window STL export notifications (`Plater::export_stl`). */
  exportNotices?: string[];
  /** Arrange/orient warnings from the last job (`BBLPlateInfo`). */
  plateInfoNotice?: string;
  /** G-code export finished notice (`NotificationManager::push_exporting_finished_notification`). */
  exportFinishedNotice?: string;
  /** The mixed-colour sublayer warning shown by layers_editing (GUI_ObjectList.cpp:3461-3478). */
  mixedSublayerWarning: boolean;
  /** Latest live `Print::validate` result (`Plater.cpp:11525-11560`). */
  liveValidation?: LiveValidationState;
  /** The Filament grouping dialog opened from a placement notice's regroup link. */
  plateGroupingDialog: GroupingInput | null;
  /** The flushing volumes dialog opened from the zero-flush notice's link. */
  flushingVolumesDialog: FlushingVolumes | null;
  plateSequencesDialog: SequenceInput | null;
  filamentSelection: FilamentSelection[];
  /** The selected height range item or its Layers root (`itLayer` / `itLayerRoot`). */
  layerRangeSelection: LayerRangeSelection | null;
  /** HintDatabase::m_hint_id: the current daily tip, null before the first use. */
  dailyTip: number | null;
  /** The "Daily Tips" window is open. */
  dailyTipsOpen: boolean;
  /** The two sidebar layer hint planes (`Selection::render_sidebar_layers_hints`). */
  layerRangeHint: LayerRangeHint | null;
  /** What was copied last; Paste and its enabled state follow it, not the current selection. */
  clipboardKind: ClipboardKind;
  /** ObjectList::m_clipboard process-settings cache; application state, not an undo snapshot. */
  processSettingsClipboard: ProcessSettingsClipboard | null;
  /** Incremented when a Layers/range focus closes the open gizmo (`GLCanvas3D.cpp:6250-6256`). */
  gizmoReset: number;
  /** The open viewport gizmo (`GLGizmosManager::m_current`); `assemble` hides object info. */
  activeGizmo: string | null;
  /** Open Clone dialog: the selected instances, or null. */
  cloneDialog: InstanceKey[] | null;
  /** Open Rename dialog (`ObjectList::rename_item`), with the target object/part and current name. */
  renameDialog: { object: number; volume?: number; name: string } | null;
  /** Open Edit Plate Name dialog (`PlateNameEditDialog`). */
  plateNameDialog: { plate: number; name: string } | null;
  /** Illegal rename characters warning (`Plater::show_illegal_characters_warning`). */
  renameMessage: string | null;
  importMessage?: string;
  selectedObject: number | null;
  /** World or Object field choice of the Object operations panel, shared with the viewport gizmos. */
  coordinates: CoordinateType;
  layerHeightOverlay?: LayerHeightOverlay;
  /** The selected object's selected instance item, by index (ObjectList's itInstance). */
  selectedInstance: number | null;
  /** Process option edits on top of the project config. */
  overrides: ConfigOverrides;
  processDraft: ConfigOverrides;
  /** Printer option edits on top of the selected printer preset. */
  printerDraft: ConfigOverrides;
  /** Filament option edits keyed by the edited preset name. */
  filamentDrafts: Record<string, ConfigOverrides>;
  /** Notice for skipped stored preset documents. */
  presetLoadNotice: string | null;
  /** The chosen process preset's composed values shown by `ProcessSettings`. */
  processBaseValues: { process: string; values: OptionMap } | null;
  unsavedDialog: UnsavedDialogState | null;
  noticeDialog: NoticeDialogState | null;
  confirmDialog: ConfirmDialogState | null;
  /** Pending Split to objects Auto Drop question; true is Yes (keep Z), false No/close. */
  splitAutoDropPrompt: ((keepZ: boolean) => void) | null;
  /** A split refusal message (`wxMessageBox` / `warning_catcher`). */
  splitMessage: string | null;
  /** The Add Primitive size dialog while open (`PrimitiveSizeDialog`). */
  primitiveSizePrompt: PrimitivePrompt | null;
  primitiveMessage: string | null;
  /** The Add Models unit/multipart question while open (`ModelFileQuestionDialog`). */
  modelFileQuestion: ModelFileQuestion | null;
  /** The coloured model import window (`TextureImportDialog`). */
  textureImportDialog: TextureImportDialogState | null;
  partMessage: string | null;
  listSelectionConflict: string | null;
  slice: SliceState;
  /** The setup wizard's installed printer models and nozzles (AppConfig `vendors` section). */
  installedPrinters: InstalledPrinters;
  /** The vendors of `installedPrinters` the catalog loads, `@ares-slicer/profiles` ids. */
  vendors: readonly string[];
  /** The open setup wizard: the full guide on first run, or its models-only page. */
  wizard: "first-run" | "models" | null;
  /** Selectable printers of the installed vendors (`PresetCatalog.printers`). */
  systemPrinters: readonly SelectablePrinter[];
  /** System printer models the plater printer combo lists (`PresetCatalog.printerModels`). */
  printerModels: readonly string[];
  /** Imported user preset files (MainFrame::load_config_file). */
  presetImports: readonly ParsedPresetBundle[];
  presetSelection: PresetSelection | null;
  /** A printer choice is being resolved or awaiting confirmation. */
  printerSelectionPending: boolean;
  /** Compatible processes and filaments of `presetSelection`. */
  compatible: CompatibleState | null;
  /** The printer panel of the selected or project printer. */
  printerPanel: PrinterPanel | null;
  /** The extruder cards' nozzle count (updateNozzleCountDisplay), null before a printer load. */
  nozzleCount: NozzleCountState | null;
  /** Installed system filaments, the visible ones of the filament combos (`Preset::is_visible`). */
  installedFilaments: ReadonlySet<string>;
  preview: PreviewView;
  /**
   * The current plate's ticks and the slider state for it, read when the Preview shows the plate
   * (`IMSlider::SetTicksValues` after `Preview::update_layers_slider_mode`).
   */
  plateTicks: PlateSliderTicks | null;
  /** The edited printer/process IDEX/IQEX modes and choices; null until answered. */
  plateImex: PlateImexModes | null;
  /** Why the last layer-tick load failed, shown by the status bar like the other action errors. */
  plateTicksError?: string;
  /** A tool worker failure, shown by the error notice. */
  toolError?: string;
  /** G-code window visibility (GUI_App `show_gcode_window`). */
  gcodeWindow: boolean;
  /** The wired Preferences dialog values (`persistence.ts` `StoredConfig.preferences`). */
  preferences: PreferencesConfig;
  /** `use_inches` (`StoredConfig.useInches`), shared with the Measure and Assemble tools. */
  useInches: boolean;
  /** `show_center_of_mass` (`AppConfig.cpp:427-428`), default off. */
  showCenterOfMass: boolean;
  /** The signed-in Pandar Hub account (GUI_App::is_user_login), if any. */
  cloud: CloudAccount | null;
}

/** A Pandar Hub and its unexpired session. */
export type CloudAccount = CloudSession & { hubUrl: string };

const storedCloud = storedConfig.cloud;

/** The vendor bundles `PresetBundle::apply_vendor_config` installs: those with a model (PresetBundle.cpp:1968-1975). */
export const installedVendors = (installed: InstalledPrinters) =>
  Object.keys(installed)
    .filter((vendor) => Object.keys(installed[vendor]).length > 0)
    .sort();

export const DEFAULT_PREVIEW: PreviewView = {
  layers: [0, 0],
  selection: 1,
  oneLayer: false,
  oneLayerValue: 0,
  hiddenRoles: 0,
  visibleOptions: 0,
  viewType: "FeatureType",
};

export const useApp = create<AppState>(() => ({
  theme: storedConfig.theme,
  engine: "loading",
  configDefs: new Map(),
  optionScopes: null,
  mode: storedConfig.mode,
  fieldError: null,
  file: null,
  projectName: null,
  projectFile: null,
  projectDirty: false,
  undoModified: false,
  closeProjectPrompt: null,
  saveAsPrompt: null,
  presetExportOpen: false,
  publishDialogOpen: false,
  publishError: null,
  recentFiles: [],
  recentError: null,
  scene: null,
  sessionSettings: null,
  plater: null,
  currentPlate: 0,
  arrange: null,
  arranging: false,
  orienting: false,
  plateSlices: {},
  plateErrors: {},
  allPlatesStats: false,
  optionJump: null,
  plateThumbnails: [],
  plateGrouping: null,
  plateGroupingRevision: 0,
  plateGroupingDialog: null,
  flushingVolumesDialog: null,
  plateSequencesDialog: null,
  typedSettings: null,
  loadingFile: false,
  openingStlSession: false,
  stepImport: null,
  archivePrompt: null,
  pendingImportFile: null,
  projectPresetWarning: null,
  spiralVasePrompt: null,
  simplify: null,
  simplifyMessage: null,
  simplifyNotice: null,
  dismissedSimplifyNotices: [],
  wipeTowerNotices: [],
  cgalFinishedNotice: null,
  paintingRemovedNotice: null,
  fixModelNotices: [],
  publishedOpen: null,
  publishedPending: null,
  objectInfoLoad: null,
  calibrationDialog: null,
  mixedSublayerWarning: false,
  selectedObject: null,
  selectedInstance: null,
  filamentSelection: [],
  layerRangeSelection: null,
  dailyTip: null,
  dailyTipsOpen: false,
  layerRangeHint: null,
  coordinates: "world",
  clipboardKind: "none",
  processSettingsClipboard: null,
  gizmoReset: 0,
  activeGizmo: null,
  cloneDialog: null,
  renameDialog: null,
  plateNameDialog: null,
  renameMessage: null,
  objectTable: null,
  overrides: {},
  processDraft: {},
  printerDraft: {},
  filamentDrafts: {},
  presetLoadNotice: null,
  processBaseValues: null,
  unsavedDialog: null,
  noticeDialog: null,
  confirmDialog: null,
  splitAutoDropPrompt: null,
  splitMessage: null,
  primitiveSizePrompt: null,
  primitiveMessage: null,
  modelFilePrompt: null,
  modelFileQuestion: null,
  textureImportDialog: null,
  partMessage: null,
  listSelectionConflict: null,
  slice: { status: "idle" },
  installedPrinters: storedConfig.installedPrinters,
  vendors: installedVendors(storedConfig.installedPrinters),
  wizard: null,
  systemPrinters: [],
  printerModels: [],
  presetImports: [],
  presetSelection: null,
  printerSelectionPending: false,
  compatible: null,
  installedFilaments: new Set(storedConfig.installedFilaments),
  printerPanel: null,
  plateTicks: null,
  plateImex: null,
  nozzleCount: null,
  preview: DEFAULT_PREVIEW,
  gcodeWindow: storedConfig.gcodeWindow,
  preferences: { ...DEFAULT_PREFERENCES, ...storedConfig.preferences },
  useInches: storedConfig.useInches ?? false,
  showCenterOfMass: loadShowCenterOfMass(),
  cloud:
    storedCloud?.session && Date.parse(storedCloud.session.expiresAt) > Date.now()
      ? { hubUrl: storedCloud.hubUrl, ...storedCloud.session }
      : null,
}));

// A Layers/range selection is only valid while the other selection fields have not changed since:
// any other selection change clears it here, in one place (`GLCanvas3D.cpp:6250-6256`).
useApp.subscribe((state, previous) => {
  const selectionChanged =
    state.selectedObject !== previous.selectedObject ||
    state.selectedInstance !== previous.selectedInstance ||
    state.filamentSelection !== previous.filamentSelection;
  if (
    selectionChanged &&
    state.layerRangeSelection !== null &&
    state.layerRangeSelection === previous.layerRangeSelection
  )
    useApp.setState({ layerRangeSelection: null, layerRangeHint: null });
});

let previousPlater: PlaterSession | null = null;
useApp.subscribe((state) => {
  if (state.plater === previousPlater) return;
  previousPlater = state.plater;
  if (state.clipboardKind === "ranges") useApp.setState({ clipboardKind: "none" });
});

/** Sets the shared World/Object field choice (`GizmoObjectManipulation::set_coordinates_type`). */
export function setCoordinateType(coordinates: CoordinateType) {
  useApp.setState({ coordinates });
}

/** A single whole copy or parts of one object allow the Object choice. */
function sameObjectSelection(state: AppState) {
  const targets = state.filamentSelection;
  const part = targets.some((target) => target.volume !== undefined);
  if (state.selectedObject === null || targets.length === 0) return null;
  if (part) return targets.every((target) => target.volume !== undefined) ? "parts" : null;
  const objects = new Set(targets.map((target) => target.object));
  return objects.size <= 1 ? "whole" : null;
}

let singleCopySelection = false;
let partSelection = false;
useApp.subscribe((state) => {
  const kind = sameObjectSelection(state);
  if (kind === "parts") {
    if (!partSelection && state.coordinates !== "world") useApp.setState({ coordinates: "world" });
    partSelection = true;
    singleCopySelection = true;
  } else if (kind === "whole") {
    if ((!singleCopySelection || partSelection) && state.coordinates !== "world")
      useApp.setState({ coordinates: "world" });
    partSelection = false;
    singleCopySelection = true;
  } else {
    partSelection = false;
    singleCopySelection = false;
    if (state.coordinates !== "world") useApp.setState({ coordinates: "world" });
  }
});
