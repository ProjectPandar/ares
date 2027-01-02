import { PlaterPrimitiveMethods } from "./platerPrimitiveMethods.js";
import type { CutArgs, CutEdit } from "./protocol.js";
import type { FixModelResult, ObjectInfoResult, ObjectInfoSelection, PlaterFixModelEdit } from "./fixModelProtocol.js";
import type { MeshBooleanResult, PlaterMeshBooleanEdit } from "./meshBooleanProtocol.js";
import type { FilamentSlotEdit } from "./filamentSlots.js";
import { applyTexturedImportRequest, type AppliedTexturedImport } from "./textureImportClient.js";
import type { ProjectRuleFacts, RuleFilamentSlotFacts, RuleSceneFacts } from "./configRules.js";
import type { DeleteVolumeResult, VolumeKey } from "./clipboardProtocol.js";
import type { PlaterSessionHandle } from "./platerSessionHandle.js";
export type { DeleteVolumeRefusal, DeleteVolumeResult, VolumeKey } from "./clipboardProtocol.js";
import type { PresetCatalog } from "./presetCatalog.js";
import type { PurgeMode, PurgeModeOperation, PurgeModeState } from "./purgeMode.js";
import type { SliceHandOver } from "./sliceHandover.js";
import type { SliceResult, ValidationOutcome } from "./toolpaths.js";
import type { TextFontMetadata, TextVolumeSettings, TextVolumeType } from "./textVolume.js";
import type { SvgMirrorAxis, SvgVolumeSettings, SvgVolumeType, SvgVolumeUpdate } from "./svgVolume.js";
import type {
  ArrangeSettings,
  CoordinateType,
  CutPlacement,
  CutPlane,
  ArrangeSettingsModel,
  CalibrationPresetEdits,
  FilamentTarget,
  InstanceKey,
  FlushingVolumes,
  FlushingVolumesRoute,
  LayerHeightProfileEdit,
  LayerHeightProfileEditResult,
  LayOnFacePlane,
  LayerHeightProfileSettings,
  OptionMap,
  ParsedPresetBundle,
  PlateImexModes,
  PlateImexModesSettings,
  PlaterLayout,
  ProfileSelection,
  ProfileSliceOptions,
  ProjectPresetSelection,
  Scene,
  SlicingStatus,
} from "./types.js";
import * as worker from "./workerClient.js";

/**
 * An editable plater held in the slicer worker, like OrcaSlicer's `Plater` with its
 * `Model` and `PartPlateList`: instance moves and rotations, plate add/delete, and per-plate
 * slicing of the edited project. `object` and `instance` index `Scene.objects` and their
 * `instances`; coordinates are world (plater scene) millimetres. Each edit resolves to the
 * new layout. Create with `AresSlicer.createPlaterSession`; `free` it when replaced.
 */
export class PlaterSession extends PlaterPrimitiveMethods {
  /** @internal */
  public constructor(...args: ConstructorParameters<typeof PlaterSessionHandle>) {
    super(...args);
  }

  /** @internal The loaded file's name, for a helper engine opening this session's saved project. */
  async sourceFilename(): Promise<string> {
    return (await this.request({ kind: "platerSourceFilename", sessionId: this.sessionId })) as string;
  }

  /** @internal The reduced catalog JSON for a helper engine's selected presets. */
  async selectionCatalogJson(
    catalog: string | PresetCatalog,
    selection: ProfileSelection | ProjectPresetSelection,
  ): Promise<string> {
    return (await this.request({
      kind: "platerSelectionCatalogJson",
      sessionId: this.sessionId,
      catalog: worker.catalogRef(catalog),
      selection: JSON.stringify(selection),
    })) as string;
  }

  /** @internal Accepts a helper hand-over into this main session and keeps its preview. */
  async acceptSliceHandOver(plate: number, handover: SliceHandOver): Promise<void> {
    await this.request({
      kind: "platerAcceptSliceHandOver",
      sessionId: this.sessionId,
      plate,
      handover,
    });
  }

  /** Current edited machine/process/filament presets, including those adopted from an imported project. */
  async currentProfiles(overrides: Record<string, string | string[]> = {}): Promise<ParsedPresetBundle> {
    const request = worker.platerOverridesRequest("platerCurrentProfiles", this.sessionId, overrides);
    return (await this.request(request)) as ParsedPresetBundle;
  }

  /** The IDEX/IQEX plate modes from the edited presets or option overrides. */
  async plateImexModes(settings?: PlateImexModesSettings): Promise<PlateImexModes> {
    return (await this.request(worker.plateImexModesRequest(this.sessionId, settings))) as PlateImexModes;
  }

  /** `LayerRangeEditor::get_value`: parses one height range bound field, rejecting invalid text. */
  async parseLayerRangeBound(text: string): Promise<number> {
    return (await this.request({ kind: "parseLayerRangeBound", text })) as number;
  }

  /** `Plater::on_config_change`: keep this session, take over composed presets/drafts. */
  async applyConfigChange(
    catalog: string | PresetCatalog,
    selection: ProfileSelection | ProjectPresetSelection,
    options: ProfileSliceOptions,
  ): Promise<{ bedChanged: boolean; layout: PlaterLayout }> {
    const ref = typeof catalog === "string" ? catalog : catalog.workerId;
    return (await this.request({
      kind: "platerApplyConfigChange",
      sessionId: this.sessionId,
      catalog: ref,
      selection: JSON.stringify(selection),
      options: JSON.stringify(options),
    })) as { bedChanged: boolean; layout: PlaterLayout };
  }

  /** The edited project as `loadScene` returns it, with every plate's `origin`. */
  async scene(): Promise<Scene> {
    return (await this.request({ kind: "platerScene", sessionId: this.sessionId })) as Scene;
  }

  /** The calibration notices of the prepared session, handed out once. */
  async takeCalibrationNotices(): Promise<string[]> {
    return (await this.request({
      kind: "platerTakeCalibrationNotices",
      sessionId: this.sessionId,
    })) as string[];
  }

  /** The calibration preset edits of the prepared session, handed out once. */
  async takeCalibrationEdits(): Promise<CalibrationPresetEdits | null> {
    return (await this.request({
      kind: "platerTakeCalibrationEdits",
      sessionId: this.sessionId,
    })) as CalibrationPresetEdits | null;
  }

  /** Runs one Mesh Boolean gizmo operation and returns its tagged outcome and layout. */
  meshBoolean(edit: PlaterMeshBooleanEdit): Promise<MeshBooleanResult> {
    return this.request({ kind: "platerMeshBoolean", sessionId: this.sessionId, edit }) as Promise<MeshBooleanResult>;
  }

  /** Object/instance selection Fix Model (`GUI_ObjectList.cpp:6439-6444`). */
  fixModel(objects: readonly number[], keepPainting = false): Promise<FixModelResult> {
    return this.#fixModel({ mode: "objects", objects, keepPainting });
  }
  /** Part selection Fix Model on the chosen volumes of one object (0-based indices). */
  fixModelVolumes(object: number, volumes: readonly number[], keepPainting = false): Promise<FixModelResult> {
    return this.#fixModel({ mode: "volumes", object, volumes, keepPainting });
  }
  /** Plate menu Fix All (current plate) or Fix All Plates. */
  fixAllModels(allPlates: boolean, keepPainting = false): Promise<FixModelResult> {
    return this.#fixModel({ mode: "all", allPlates, keepPainting });
  }
  #fixModel(edit: PlaterFixModelEdit): Promise<FixModelResult> {
    return this.request({ kind: "platerFixModel", sessionId: this.sessionId, edit }) as Promise<FixModelResult>;
  }
  /** `Plater::show_object_info` for the selected object-list items. */
  async objectInfo(selection: readonly ObjectInfoSelection[], useInches = false): Promise<ObjectInfoResult> {
    return (await this.request({
      kind: "platerObjectInfo",
      sessionId: this.sessionId,
      selection: [...selection],
      useInches,
    })) as ObjectInfoResult;
  }

  /** Auto-orients all or one selected object; pass `currentPlate` for Shift+Q scope. */
  autoOrient(selectedObject: number | null, currentPlate: number | null = null): Promise<PlaterLayout> {
    return this.edit({ op: "autoOrient", selectedObject, currentPlate });
  }

  /** Candidate planes from `LayOnFace.cpp`, in native descending-area order. */
  async layOnFacePlanes(object: number, instance: number): Promise<LayOnFacePlane[]> {
    return this.instanceQuery("platerLayOnFacePlanes", object, instance);
  }

  /** Places one grouped candidate face down and drops only that instance onto the bed. */
  layOnFace(object: number, instance: number, normal: [number, number, number]): Promise<PlaterLayout> {
    return this.edit({ op: "layOnFace", object, instance, normal });
  }

  /**
   * Cuts at a bed height or oriented frame. With `keepAsParts`, both halves drop as one object.
   * A horizontal `dowel` cut keeps both halves plus the pin as separate objects.
   * A horizontal `plug` or `snap` cut keeps an upper hole and a lower peg, with no separate pin.
   * A `groove` cut takes a proper orthonormal rotation frame with local-X positioning and keeps both halves of one Dovetail groove.
   */
  cut(...[object, instance, plane, keepUpper, keepLower, placement, keepPaint]: CutArgs): Promise<PlaterLayout> {
    const result = typeof keepUpper === "boolean" ? { keepUpper, keepLower, placement, keepPaint } : keepUpper;
    // CutArgs already pairs each cut result with its plane form.
    return this.edit({ op: "cut", object, instance, plane, result } as CutEdit);
  }

  cutByContour(
    object: number,
    instance: number,
    options: {
      plane: CutPlane;
      selected: readonly boolean[];
      keepUpper?: boolean;
      keepLower?: boolean;
      placement?: CutPlacement;
      keepPaint?: boolean;
    },
  ): Promise<PlaterLayout> {
    return this.edit({
      op: "cutByContour",
      object,
      instance,
      plane: options.plane,
      selected: [...options.selected],
      placement: options.placement,
      keepUpper: options.keepUpper,
      keepLower: options.keepLower,
      keepPaint: options.keepPaint,
    });
  }

  applyTexturedImport(object: number, textureHandle: number): Promise<AppliedTexturedImport> {
    return this.request(
      applyTexturedImportRequest(this.sessionId, object, textureHandle),
    ) as Promise<AppliedTexturedImport>;
  }

  editFilamentSlots(edit: FilamentSlotEdit): Promise<PlaterLayout> {
    return this.edit({ op: "editFilamentSlots", edit });
  }

  async purgeMode(): Promise<PurgeMode> {
    return (await this.#purgeMode({ op: "read" })) as PurgeMode;
  }

  async setPurgeMode(mode: PurgeMode): Promise<boolean> {
    return (await this.#purgeMode({ op: "set", mode })) as boolean;
  }

  /** Loads `printer` options, or the project's own printer without them, into the project mode. */
  async syncPurgeMode(printer?: OptionMap): Promise<PurgeModeState> {
    return (await this.#purgeMode({ op: "sync", printer: printer && JSON.stringify(printer) })) as PurgeModeState;
  }

  async inheritPurgeMode(previous: PlaterSession): Promise<void> {
    await this.#purgeMode({ op: "inherit", previous: previous.sessionId });
  }

  #purgeMode(operation: PurgeModeOperation) {
    return this.request({ kind: "platerPurgeMode", sessionId: this.sessionId, operation });
  }

  /**
   * The loaded project config's `DynamicPrintConfig::validate()` errors, key to message, which
   * OrcaSlicer's GUI shows as a warning while the project still loads (Plater.cpp:9462-9481).
   */
  async invalidValues(): Promise<Record<string, string>> {
    return (await this.request({ kind: "platerInvalidValues", sessionId: this.sessionId })) as Record<string, string>;
  }

  /**
   * Project-derived rule facts: model materials, plater filament selectors and variable layer,
   * with the selected/edited filament preset facts when presets are selected.
   */
  async configRuleProjectFacts(
    processConfig: Record<string, unknown>,
    filamentFacts?: readonly RuleFilamentSlotFacts[],
  ): Promise<ProjectRuleFacts> {
    return (await this.request({
      kind: "platerConfigRuleProjectFacts",
      sessionId: this.sessionId,
      processConfig: JSON.stringify(processConfig),
      filamentFacts: filamentFacts ? JSON.stringify(filamentFacts) : "",
    })) as ProjectRuleFacts;
  }

  /** Facts the rules read when the scene changes: used filaments, variable layer and slots. */
  async configRuleSceneFacts(): Promise<RuleSceneFacts> {
    return (await this.request({
      kind: "platerConfigRuleSceneFacts",
      sessionId: this.sessionId,
    })) as RuleSceneFacts;
  }

  /** Selected-profile settings composed from the session's complete original model. */
  async profileSettings(
    catalog: string | PresetCatalog,
    selection: ProfileSelection,
    options: ProfileSliceOptions,
  ): Promise<OptionMap> {
    const request = worker.presetRequest("platerProfileSettings", this.sessionId, catalog, selection, options);
    return (await this.request(request)) as OptionMap;
  }

  /**
   * "Add instance" (`Plater::increase_instances`): `num` copies of object `object`'s last instance,
   * each moved by 5% of the larger bed side from the previous. Rejects when an instance is not
   * printable.
   */
  increaseInstances(object: number, num = 1): Promise<PlaterLayout> {
    return this.edit({ op: "increaseInstances", object, num });
  }

  /** "Remove instance" (`Plater::decrease_instances`): object `object`'s last `num` instances. */
  decreaseInstances(object: number, num = 1): Promise<PlaterLayout> {
    return this.edit({ op: "decreaseInstances", object, num });
  }

  /**
   * The object menu's "Delete" (`Plater::priv::delete_object_from_model`): object `object` leaves the
   * model and its plates; later objects move up one index.
   */
  deleteObject = (object: number): Promise<PlaterLayout> => this.edit({ op: "deleteObject", object });
  splitInstances = (object: number, instances: readonly number[]): Promise<PlaterLayout> =>
    this.edit({ op: "splitInstances", object, instances });
  splitToObjects = (object: number, keepZ = false, keepPainting = false): Promise<PlaterLayout> =>
    this.edit({ op: "splitToObjects", object, keepZ, keepPainting });
  wouldSplitLeaveFloatingParts = async (object: number): Promise<boolean> =>
    (await this.request({ kind: "platerWouldSplitLeaveFloatingParts", sessionId: this.sessionId, object })) as boolean;
  splitToParts = (object: number, volume: number, keepPainting = false): Promise<PlaterLayout> =>
    this.edit({ op: "splitToParts", object, volume, keepPainting });
  centerObject = (object: number): Promise<PlaterLayout> => this.edit({ op: "centerObject", object });
  centerObjects = (objects: readonly number[]): Promise<PlaterLayout> => this.edit({ op: "centerObjects", objects });
  async convertUnitQuestions(
    objects: readonly number[],
    volumes: readonly number[],
    conversion: import("./types.js").ConversionType,
  ): Promise<import("./types.js").GeometryQuestion[]> {
    return (await this.request({
      kind: "platerConvertUnitQuestions",
      sessionId: this.sessionId,
      objects,
      volumes,
      conversion,
    })) as import("./types.js").GeometryQuestion[];
  }
  convertUnits = (
    objects: readonly number[],
    volumes: readonly number[],
    conversion: import("./types.js").ConversionType,
    answers: readonly boolean[],
  ): Promise<PlaterLayout> => this.edit({ op: "convertUnits", objects, volumes, conversion, answers });
  align = (
    alignType: "front" | "back" | "left" | "right" | "centerX" | "centerY" | "bottom" | "centerZ" | "top",
    objects: readonly number[],
    parent: "selection" | "plate" = "selection",
  ): Promise<PlaterLayout> => this.edit({ op: "align", alignType, parent, objects });
  alignInstances = (
    instances: readonly (readonly [number, number])[],
    alignType: "front" | "back" | "left" | "right" | "centerX" | "centerY" | "bottom" | "centerZ" | "top",
    parent: "selection" | "plate",
    coordinates: CoordinateType,
  ): Promise<PlaterLayout> => this.edit({ op: "align", alignType, parent, instances, coordinates });
  distribute = (distributeType: "x" | "y" | "z", objects: readonly number[]): Promise<PlaterLayout> =>
    this.edit({ op: "distribute", distributeType, objects });
  distributeInstances = (
    instances: readonly (readonly [number, number])[],
    distributeType: "x" | "y" | "z",
    coordinates: CoordinateType,
  ): Promise<PlaterLayout> => this.edit({ op: "distribute", distributeType, instances, coordinates });
  alignParts = (
    object: number,
    instance: number,
    volumes: readonly number[],
    mode: "instance" | "volume",
    alignType: "front" | "back" | "left" | "right" | "centerX" | "centerY" | "bottom" | "centerZ" | "top",
    parent: "selection" | "plate",
    coordinates: CoordinateType,
  ): Promise<PlaterLayout> =>
    this.edit({ op: "alignParts", object, instance, volumes, mode, alignType, parent, coordinates });
  distributeParts = (
    object: number,
    instance: number,
    volumes: readonly number[],
    mode: "instance" | "volume",
    distributeType: "x" | "y" | "z",
    coordinates: CoordinateType,
  ): Promise<PlaterLayout> =>
    this.edit({ op: "distributeParts", object, instance, volumes, mode, distributeType, coordinates });
  fillBedWithCopies = (object: number, instance: number, settings: ArrangeSettings): Promise<PlaterLayout> =>
    this.edit({ op: "fillBedWithCopies", object, instance, settings });
  fillBedWithInstances = (object: number, instance: number, settings: ArrangeSettings): Promise<PlaterLayout> =>
    this.edit({ op: "fillBedWithInstances", object, instance, settings });
  dropObjects = (selection: readonly InstanceKey[]): Promise<PlaterLayout> =>
    this.edit({ op: "dropObjects", selection });
  canDropObjects = async (selection: readonly InstanceKey[]): Promise<boolean> =>
    (await this.request({ kind: "platerCanDropObjects", sessionId: this.sessionId, selection })) as boolean;
  canDropParts = async (parts: readonly [number, number, number][]): Promise<boolean> =>
    (await this.request({ kind: "platerCanDropParts", sessionId: this.sessionId, parts })) as boolean;
  dropParts = (parts: readonly [number, number, number][]): Promise<PlaterLayout> =>
    this.edit({ op: "dropParts", parts });
  togglePrintable = (object: number, instance: number | undefined): Promise<PlaterLayout> =>
    this.edit({ op: "togglePrintable", object, instance });
  setPrintable = (objects: readonly number[], value: boolean): Promise<PlaterLayout> =>
    this.edit({ op: "setPrintable", objects, value });
  toggleAutoDrop = (objects: readonly number[]): Promise<PlaterLayout> => this.edit({ op: "toggleAutoDrop", objects });
  setAutoDrop = (objects: readonly number[], value: boolean): Promise<PlaterLayout> =>
    this.edit({ op: "setAutoDrop", objects, value });
  copySelection = (selection: readonly InstanceKey[]): Promise<PlaterLayout> =>
    this.edit({ op: "copySelection", selection });
  cutSelection = (selection: readonly InstanceKey[]): Promise<PlaterLayout> =>
    this.edit({ op: "cutSelection", selection });
  deleteSelection = (selection: readonly VolumeKey[]): Promise<DeleteVolumeResult> =>
    this.edit<DeleteVolumeResult>({ op: "deleteSelection", selection });
  deleteVolumeRows = (object: number, volumeIds: readonly number[]): Promise<DeleteVolumeResult> =>
    this.edit<DeleteVolumeResult>({ op: "deleteVolumeRows", object, volumeIds });
  assemble = (objects: readonly number[], instances: readonly InstanceKey[]): Promise<PlaterLayout> =>
    this.edit({ op: "assemble", objects, instances });
  pasteClipboard = (): Promise<PlaterLayout> => this.edit({ op: "pasteClipboard" });
  cloneObjects = (
    selection: readonly InstanceKey[],
    count: number,
    arrange: boolean,
    settings: ArrangeSettings,
  ): Promise<PlaterLayout> => this.edit({ op: "cloneObjects", selection, count, arrange, settings });

  /** "Delete" of one instance (`Plater::remove_selected`); a lone instance deletes its object. */
  deleteInstance(object: number, instance: number): Promise<PlaterLayout> {
    return this.edit({ op: "deleteInstance", object, instance });
  }

  /** "Delete All" (`Plater::priv::delete_all_objects_from_model`): every object leaves; the plates stay. */
  deleteAllObjects(): Promise<PlaterLayout> {
    return this.edit({ op: "deleteAllObjects" });
  }

  /** The plate menu's "Delete All" (`Selection::remove_curr_plate`) on the current plate. */
  deletePlateObjects(): Promise<PlaterLayout> {
    return this.edit({ op: "deletePlateObjects" });
  }

  /**
   * "Set number of instances" (`Plater::set_number_of_copies`): instances added or removed to reach
   * `num` (0 to 1000); 0 removes the object unless it has a single instance.
   */
  setNumberOfCopies(object: number, num: number): Promise<PlaterLayout> {
    return this.edit({ op: "setNumberOfCopies", object, num });
  }

  /** Appends a plate to the grid (`PartPlateList::create_plate`). */
  addPlate(): Promise<PlaterLayout> {
    return this.edit({ op: "addPlate" });
  }
  duplicatePlate(): Promise<PlaterLayout> {
    return this.edit({ op: "duplicatePlate" });
  }
  renameObject(object: number, name: string): Promise<PlaterLayout> {
    return this.edit({ op: "renameObject", object, name });
  }

  renamePart(object: number, volume: number, name: string): Promise<PlaterLayout> {
    return this.edit({ op: "renamePart", object, volume, name });
  }

  renamePlate(plate: number, name: string): Promise<PlaterLayout> {
    return this.edit({ op: "renamePlate", plate, name });
  }

  /** Whether the edited config has a template that mentions `plate_name` (`PartPlate.cpp:4372-4382`). */
  async usesPlateName(): Promise<boolean> {
    return (await this.request({ kind: "platerUsesPlateName", sessionId: this.sessionId })) as boolean;
  }

  orderObjects(order: "name" | "filament" | "height" | "size", allPlates: boolean): Promise<PlaterLayout> {
    return this.edit({ op: "orderObjects", order, allPlates });
  }

  moveObject(from: number, to: number): Promise<PlaterLayout> {
    return this.edit({ op: "moveObject", from, to });
  }

  moveVolume(object: number, from: number, to: number): Promise<PlaterLayout> {
    return this.edit({ op: "moveVolume", object, from, to });
  }

  /** The rows that take a dragged object/part row (`PlaterSession::list_drop_targets`). */
  async listDropTargets(object: number, volume?: number): Promise<number[]> {
    const targets = (await this.request({
      kind: "platerListDropTargets",
      sessionId: this.sessionId,
      object,
      volume,
    })) as Uint32Array;
    return Array.from(targets);
  }
  deleteAllConnectors(object: number): Promise<PlaterLayout> {
    return this.edit({ op: "deleteAllConnectors", object });
  }

  invalidateCut(object: number): Promise<PlaterLayout> {
    return this.edit({ op: "invalidateCut", object });
  }

  /** `Plater::priv::can_set_instance_to_object` (`Plater.cpp:14898-14902`). */
  async canSetInstanceToObject(object: number): Promise<boolean> {
    return (await this.request({ kind: "platerCanSetInstanceToObject", sessionId: this.sessionId, object })) as boolean;
  }

  /**
   * Deletes the plate at 0-based `index` with its instances' assignment; later plates and their
   * instances move up one place (`PartPlateList::delete_plate`). The sole plate stays.
   */
  deletePlate(index: number): Promise<PlaterLayout> {
    return this.edit({ op: "deletePlate", index });
  }

  /** Moves the plate at 0-based `index` to the front, keeping its objects, settings and slices. */
  movePlate(index: number): Promise<PlaterLayout> {
    return this.edit({ op: "movePlate", index });
  }

  /** Sets the plate's own IDEX/IQEX mode; empty or `"primary"` erases the key. */
  setPlateImexMode(plate: number, mode: string): Promise<PlaterLayout> {
    return this.edit({ op: "setPlateImexMode", plate, mode });
  }

  /** Sets the plate's head -> filament map (`PartPlate::set_imex_head_filament_map`). */
  setPlateImexHeadFilamentMap(plate: number, map: Record<string, number>): Promise<PlaterLayout> {
    return this.edit({ op: "setPlateImexHeadFilamentMap", plate, map });
  }

  /** Makes plate `index` (0-based) current (`PartPlateList::select_plate`); "Arrange all" reads its skirt offset. */
  selectPlate(index: number): Promise<PlaterLayout> {
    return this.edit({ op: "selectPlate", index });
  }

  /**
   * Locks or unlocks the plate at 0-based `index` (`PartPlateList::lock_plate`). "Arrange all" leaves
   * a locked plate's instances where they are, and the plate's own arrange rejects.
   */
  lockPlate(index: number, locked: boolean): Promise<PlaterLayout> {
    return this.edit({ op: "lockPlate", index, locked });
  }

  /**
   * Arranges every plate, or with `plate` (0-based) that plate alone (`ArrangeJob`). Rejects with the
   * message when the project needs what is not ported; the plater then stays as it was.
   */
  arrange(settings: ArrangeSettings, plate?: number): Promise<PlaterLayout> {
    return this.edit({ op: "arrange", plate, settings });
  }

  /** Loads one font file once into the worker session; bytes never enter the 3MF. */
  registerTextFont(path: string, data: Uint8Array): Promise<PlaterLayout> {
    return this.edit({ op: "registerTextFont", path, data });
  }

  /** Adds a text object (`EmbossJob.cpp:1063-1180`). */
  addTextObject(settings: TextVolumeSettings, bed?: [number, number]): Promise<PlaterLayout> {
    return this.edit({ op: "addTextObject", settings, bed });
  }

  /** Adds a text part, negative part or modifier to an existing object. */
  addTextVolume(
    object: number,
    volumeType: TextVolumeType,
    settings: TextVolumeSettings,
    transform?: string,
  ): Promise<PlaterLayout> {
    return this.edit({ op: "addTextVolume", object, volumeType, settings, transform });
  }

  /** Edits an existing text volume; empty text leaves it unchanged until close. */
  updateTextVolume(object: number, volume: number, settings: TextVolumeSettings): Promise<PlaterLayout> {
    return this.edit({ op: "updateTextVolume", object, volume, settings });
  }

  /** Moves a text volume along its local Z or re-projects per glyph with the new distance. */
  setTextVolumeFromSurface(
    object: number,
    volume: number,
    distance: number | null,
    previous: number | null,
  ): Promise<PlaterLayout> {
    return this.edit({ op: "setTextVolumeFromSurface", object, volume, distance, previous });
  }

  /** Changes the text volume operation; a switch from or into a part re-embosses it. */
  setTextVolumeType(object: number, volume: number, volumeType: TextVolumeType): Promise<PlaterLayout> {
    return this.edit({ op: "setTextVolumeType", object, volume, volumeType });
  }

  /** Closes a text edit, deleting the volume or sole-volume object when `text` is empty. */
  closeTextVolume(object: number, volume: number, text: string): Promise<PlaterLayout> {
    return this.edit({ op: "closeTextVolume", object, volume, text });
  }

  /** Adds an SVG object; `data` is the SVG file bytes and `path` its file name. */
  addSvgObject(data: Uint8Array, path: string, bed?: [number, number]): Promise<PlaterLayout> {
    return this.edit({ op: "addSvgObject", data, path, bed });
  }

  /** Adds an SVG part, negative part or modifier to an object. */
  addSvgVolume(object: number, volumeType: SvgVolumeType, data: Uint8Array, path: string): Promise<PlaterLayout> {
    return this.edit({ op: "addSvgVolume", object, volumeType, data, path });
  }

  /** Changes depth and/or width/height of an SVG volume. */
  updateSvgVolume(object: number, volume: number, update: SvgVolumeUpdate): Promise<PlaterLayout> {
    return this.edit({ op: "updateSvgVolume", object, volume, update });
  }

  /** Replaces an SVG volume's source file. */
  changeSvgFile(object: number, volume: number, data: Uint8Array, path: string): Promise<PlaterLayout> {
    return this.edit({ op: "changeSvgFile", object, volume, data, path });
  }

  /** Save as: keeps the bytes and replaces the stored source path. */
  saveSvgAs(object: number, volume: number, path: string): Promise<PlaterLayout> {
    return this.edit({ op: "saveSvgAs", object, volume, path });
  }

  /** Clears the stored local path while keeping the 3MF member and bytes. */
  forgetSvgPath(object: number, volume: number): Promise<PlaterLayout> {
    return this.edit({ op: "forgetSvgPath", object, volume });
  }

  /** Clears the SVG metadata; the mesh stays as an ordinary part. */
  bakeSvgVolume(object: number, volume: number): Promise<PlaterLayout> {
    return this.edit({ op: "bakeSvgVolume", object, volume });
  }

  mirrorSvgVolume(object: number, volume: number, axis: SvgMirrorAxis): Promise<PlaterLayout> {
    return this.edit({ op: "mirrorSvgVolume", object, volume, axis });
  }

  setSvgVolumeFromSurface(
    object: number,
    volume: number,
    distance: number | null,
    previous: number | null,
  ): Promise<PlaterLayout> {
    return this.edit({ op: "setSvgVolumeFromSurface", object, volume, distance, previous });
  }

  setSvgVolumeType(object: number, volume: number, volumeType: SvgVolumeType): Promise<PlaterLayout> {
    return this.edit({ op: "setSvgVolumeType", object, volume, volumeType });
  }

  /** Stored SVG settings of a volume, or null for a non-SVG volume. */
  async svgVolumeSettings(object: number, volume: number): Promise<SvgVolumeSettings | null> {
    return (await this.request({
      kind: "platerSvgVolumeSettings",
      sessionId: this.sessionId,
      object,
      volume,
    })) as SvgVolumeSettings | null;
  }

  /** SVG bytes of an SVG volume (empty for a non-SVG volume). */
  async svgVolumeFile(object: number, volume: number): Promise<Uint8Array> {
    return (await this.request({
      kind: "platerSvgVolumeFile",
      sessionId: this.sessionId,
      object,
      volume,
    })) as Uint8Array;
  }

  /** The stored text settings of a text volume, or null for a non-text volume. */
  async textVolumeSettings(object: number, volume: number): Promise<TextVolumeSettings | null> {
    return (await this.request({
      kind: "platerTextVolumeSettings",
      sessionId: this.sessionId,
      object,
      volume,
    })) as TextVolumeSettings | null;
  }

  /** Font name-table metadata for `path`'s face. */
  async textFontMetadata(path: string, collection: number): Promise<TextFontMetadata> {
    return (await this.request({
      kind: "platerTextFontMetadata",
      sessionId: this.sessionId,
      path,
      collection,
    })) as TextFontMetadata;
  }

  /** Characters of `text` the font face has no glyph for. */
  async textFontMissingGlyphs(path: string, collection: number, text: string): Promise<string> {
    return (await this.request({
      kind: "platerTextMissingGlyphs",
      sessionId: this.sessionId,
      path,
      collection,
      text,
    })) as string;
  }

  /** The arrange settings defaults, their app-config key and the options the popup offers. */
  async arrangeSettings(): Promise<ArrangeSettingsModel> {
    return (await this.request({ kind: "platerArrangeSettings", sessionId: this.sessionId })) as ArrangeSettingsModel;
  }

  /** `settings` as the arrange popup leaves them (`GLCanvas3D::_render_arrange_menu`). */
  async shownArrangeSettings(settings: ArrangeSettings): Promise<ArrangeSettings> {
    const request = { kind: "platerShownArrangeSettings", sessionId: this.sessionId, settings } as const;
    return (await this.request(request)) as ArrangeSettings;
  }

  /** Slices a 1-based plate like `AresSlicer.sliceProject` and reports status in order. Defaults to plate 1. */
  async slice(
    plate?: number,
    overrides: Record<string, string | string[]> = {},
    onStatus?: (status: SlicingStatus) => void,
    options?: { allowMixTemp?: boolean; signal?: AbortSignal },
  ): Promise<SliceResult> {
    return this.request(
      worker.sliceRequest("platerSlice", this.sessionId, plate, overrides, options?.allowMixTemp),
      onStatus,
      options?.signal,
    ) as Promise<SliceResult>;
  }

  /** Live validation with the project's presets; same rules as `slice`, without slicing. */
  validate(
    plate: number | undefined,
    overrides: Record<string, string | string[]> = {},
    allowMixTemp = false,
  ): Promise<ValidationOutcome> {
    return this.request({
      kind: "platerValidate",
      sessionId: this.sessionId,
      plate,
      overrides: JSON.stringify(overrides),
      allowMixTemp,
    }) as Promise<ValidationOutcome>;
  }

  /** Live validation with selected presets; same rules as `sliceWithProfiles`, without slicing. */
  validateWithProfiles(
    catalog: string | PresetCatalog,
    selection: ProfileSelection | ProjectPresetSelection,
    options: ProfileSliceOptions,
    allowMixTemp = false,
  ): Promise<ValidationOutcome> {
    const request = worker.presetRequest("platerValidateWithProfiles", this.sessionId, catalog, selection, options);
    return this.request({ ...request, plate: options.plate, allowMixTemp }) as Promise<ValidationOutcome>;
  }

  /** Slices `options.plate` like `AresSlicer.sliceWithProfiles` and reports status in order. */
  async sliceWithProfiles(
    catalog: string | PresetCatalog,
    selection: ProfileSelection | ProjectPresetSelection,
    options: ProfileSliceOptions,
    onStatus?: (status: SlicingStatus) => void,
  ): Promise<SliceResult> {
    const request = worker.profileSliceRequest("platerSliceWithProfiles", this.sessionId, catalog, selection, options);
    return this.request(request, onStatus, options.signal) as Promise<SliceResult>;
  }

  layerHeightBrushTexture(object: number): Promise<Uint8Array<ArrayBuffer>> {
    return this.request({ kind: "platerLayerHeightTexture", sessionId: this.sessionId, object }) as Promise<
      Uint8Array<ArrayBuffer>
    >;
  }

  editLayerHeightProfile(
    object: number,
    edit: LayerHeightProfileEdit,
    settings: LayerHeightProfileSettings,
  ): Promise<LayerHeightProfileEditResult> {
    const request = worker.layerHeightProfileRequest(this.sessionId, object, edit, settings);
    return this.request(request) as Promise<LayerHeightProfileEditResult>;
  }

  /**
   * Applies a mesh already simplified by the detached Simplify worker to volume `volume` of object
   * `object` (scene ids). Clears painting on the object's volumes and returns the applied layout.
   */
  async applySimplifiedMesh(
    object: number,
    volume: number,
    vertices: Float32Array,
    indices: Uint32Array,
    keepPainting: boolean,
  ): Promise<{ paintingRemoved: boolean; layout: PlaterLayout }> {
    const request = {
      kind: "platerApplySimplifiedMesh",
      sessionId: this.sessionId,
      object,
      volume,
      vertices: vertices.slice(),
      indices: indices.slice(),
      keepPainting,
    } as const;
    return (await this.request(request)) as { paintingRemoved: boolean; layout: PlaterLayout };
  }

  /** The Flushing volumes dialog's data, composed as the matching save composes the project. */
  async flushingVolumes(route: FlushingVolumesRoute<PresetCatalog>): Promise<FlushingVolumes> {
    return (await this.request(worker.flushingVolumesRequest(this.sessionId, route))) as FlushingVolumes;
  }

  /**
   * Makes the latest slice of plate `plate` (1-based) the toolpaths `AresSlicer.viewRange` and the
   * other view calls apply to, as switching plates reloads that plate's G-code preview
   * (`PartPlateList::get_current_slice_result`). Each plate's latest slice is kept until an edit.
   * Resolves `false` when the plate has no slice to show.
   */
  async preview(plate: number): Promise<boolean> {
    return (await this.request({ kind: "platerPreview", sessionId: this.sessionId, plate })) as boolean;
  }

  /** Applies a filament choice to the scene ids in selection order. */
  setFilament(targets: readonly FilamentTarget[], slot: number, count: number): Promise<PlaterLayout> {
    return this.edit({ op: "setFilament", targets, slot, count });
  }

  /** Changes one filament cell; an object choice clears all of its volume overrides. */
  setFilamentCell(target: FilamentTarget, slot: number, count: number): Promise<PlaterLayout> {
    return this.edit({ op: "setFilamentCell", target, slot, count });
  }
  /** Opens the Measure tool: clears selections and previously cached volume partitions. */
}
