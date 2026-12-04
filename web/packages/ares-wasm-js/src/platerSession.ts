import type { PresetCatalog } from "./presetCatalog.js";
import type { CutArgs, PlaterEdit, RequestBody } from "./protocol.js";
import type { SliceResult } from "./toolpaths.js";
import type {
  ArrangeSettings,
  ArrangeSettingsModel,
  FilamentSlotEdit,
  FilamentTarget,
  FlushingVolumes,
  FlushingVolumesRoute,
  LayerHeightProfileEdit,
  LayOnFacePlane,
  LayerHeightProfileSettings,
  OptionMap,
  ParsedPresetBundle,
  PlaterLayout,
  PlateSliderTicks,
  PlateTicks,
  ProfileSelection,
  ProfileSliceOptions,
  ProjectPresetSelection,
  ScaleAndSize,
  ScaleEdit,
  Scene,
  SlicingStatus,
} from "./types.js";
import * as worker from "./workerClient.js";

type Call = (body: RequestBody, onStatus?: (status: SlicingStatus) => void) => Promise<unknown>;
type Vec3 = [number, number, number];
type Axis = 0 | 1 | 2;

/**
 * An editable plater held in the slicer worker, like OrcaSlicer's `Plater` with its
 * `Model` and `PartPlateList`: instance moves and rotations, plate add/delete, and per-plate
 * slicing of the edited project. `object` and `instance` index `Scene.objects` and their
 * `instances`; coordinates are world (plater scene) millimetres. Each edit resolves to the
 * new layout. Create with `AresSlicer.createPlaterSession`; `free` it when replaced.
 */
export class PlaterSession {
  readonly #call: Call;
  readonly #sessionId: number;
  #nextSnapshotId = 0;

  /** @internal */
  constructor(call: Call, sessionId: number) {
    this.#call = call;
    this.#sessionId = sessionId;
  }

  /** Current edited machine/process/filament presets, including those adopted from an imported project. */
  async currentProfiles(overrides: Record<string, string | string[]> = {}): Promise<ParsedPresetBundle> {
    const request = worker.platerOverridesRequest("platerCurrentProfiles", this.#sessionId, overrides);
    return (await this.#call(request)) as ParsedPresetBundle;
  }

  /** The edited project as `loadScene` returns it, with every plate's `origin`. */
  async scene(): Promise<Scene> {
    return (await this.#call({ kind: "platerScene", sessionId: this.#sessionId })) as Scene;
  }

  /** Auto-orients all or one selected object; pass `currentPlate` for Shift+Q scope. */
  autoOrient(selectedObject: number | null, currentPlate: number | null = null): Promise<PlaterLayout> {
    return this.#edit({ op: "autoOrient", selectedObject, currentPlate });
  }

  /** Candidate planes from `LayOnFace.cpp`, in native descending-area order. */
  async layOnFacePlanes(object: number, instance: number): Promise<LayOnFacePlane[]> {
    return this.#instanceQuery("platerLayOnFacePlanes", object, instance);
  }

  /** Places one grouped candidate face down and drops only that instance onto the bed. */
  layOnFace(object: number, instance: number, normal: [number, number, number]): Promise<PlaterLayout> {
    return this.#edit({ op: "layOnFace", object, instance, normal });
  }

  /** Cuts at bed height `z` in millimetres and drops the retained halves onto the bed. */
  cut(...[object, instance, z, keepUpper, keepLower, placement]: CutArgs): Promise<PlaterLayout> {
    return this.#edit({ op: "cut", object, instance, z, keepUpper, keepLower, placement });
  }

  editFilamentSlots(edit: FilamentSlotEdit): Promise<PlaterLayout> {
    return this.#edit({ op: "editFilamentSlots", edit });
  }

  /**
   * The loaded project config's `DynamicPrintConfig::validate()` errors, key to message, which
   * OrcaSlicer's GUI shows as a warning while the project still loads (Plater.cpp:9462-9481).
   */
  async invalidValues(): Promise<Record<string, string>> {
    return (await this.#call({ kind: "platerInvalidValues", sessionId: this.#sessionId })) as Record<string, string>;
  }

  /** Selected-profile settings composed from the session's complete original model. */
  async profileSettings(
    catalog: string | PresetCatalog,
    selection: ProfileSelection,
    options: ProfileSliceOptions,
  ): Promise<OptionMap> {
    const request = worker.presetRequest("platerProfileSettings", this.#sessionId, catalog, selection, options);
    return (await this.#call(request)) as OptionMap;
  }

  /**
   * Moves an instance by `displacement` (`Selection::translate`), then drops it onto the bed
   * unless it now sinks into it (`GLCanvas3D::do_move`) and reassigns it to the plate it lies on.
   */
  translate(object: number, instance: number, displacement: Vec3): Promise<PlaterLayout> {
    return this.#edit({ op: "translate", object, instance, displacement });
  }

  /** Sets one world position coordinate of an instance (the Position fields, `change_position_value`). */
  setPosition(object: number, instance: number, axis: Axis, value: number): Promise<PlaterLayout> {
    return this.#edit({ op: "setPosition", object, instance, axis, value });
  }

  /**
   * Rotates an instance by `radians` about the world axes through its bounding-sphere centre
   * (`Selection::rotate`), then drops it onto the bed unless it sank before and after
   * (`GLCanvas3D::do_rotate`).
   */
  rotate(object: number, instance: number, radians: Vec3): Promise<PlaterLayout> {
    return this.#edit({ op: "rotate", object, instance, radians });
  }

  /**
   * Scales an instance by relative world `factor`s about its bounding-box centre, then drops it onto
   * the bed (a scale gizmo drag step, `GLGizmoScale3D` and `GLCanvas3D::do_scale`).
   */
  scale(object: number, instance: number, factor: Vec3): Promise<PlaterLayout> {
    return this.#edit({ op: "scale", object, instance, factor });
  }

  /**
   * Hands the session the installed system vendors (`PresetBundle::vendors`): the catalog built from
   * the installed vendor profiles. The arrange reads the printer's vendor from it, so a Bambu Lab
   * printer counts as one only while BBL is installed. Call it after creating the session and
   * after every change of the installed vendors; until then no vendor is installed.
   */
  async setInstalledVendors(catalog: PresetCatalog): Promise<void> {
    await this.#call({ kind: "platerSetInstalledVendors", sessionId: this.#sessionId, catalogId: catalog.workerId });
  }

  /**
   * The instance's bounding sphere `[x, y, z, radius]` (`Selection::get_bounding_sphere`): its centre is the point a
   * rotate gizmo drag turns the instance about (`Selection::setup_cache`), and the gizmo's rings circle it.
   */
  async boundingSphere(object: number, instance: number): Promise<[number, number, number, number]> {
    return this.#instanceQuery("platerBoundingSphere", object, instance);
  }

  /** The instance's absolute rotation fields in degrees (`GizmoObjectManipulation`). */
  async absoluteRotation(object: number, instance: number): Promise<Vec3> {
    return this.#instanceQuery("platerAbsoluteRotation", object, instance);
  }

  /** Sets one absolute rotation field, rotating by the change (`change_absolute_rotation_value`). */
  setAbsoluteRotation(object: number, instance: number, axis: Axis, degrees: number): Promise<PlaterLayout> {
    return this.#edit({ op: "setAbsoluteRotation", object, instance, axis, degrees });
  }

  /**
   * "Scale to build volume" (`Selection::scale_to_fit_print_volume`): the instance scales uniformly to
   * fill the current plate's free build volume and is centred there; its object's other instances
   * take the same scale. Refused on a circular bed for an object with a non-model-part volume.
   */
  scaleToFit(object: number, instance: number): Promise<PlaterLayout> {
    return this.#edit({ op: "scaleToFit", object, instance });
  }

  /** The instance's Scale (percent) and Size (mm) fields in world coordinates (`GizmoObjectManipulation`). */
  async scaleAndSize(object: number, instance: number): Promise<ScaleAndSize> {
    return this.#instanceQuery("platerScaleAndSize", object, instance);
  }

  /**
   * Sets one Scale field in percent (`change_scale_value`): the instance scales about its box centre,
   * its object's other instances take the same scale, and each drops onto the bed unless it stays
   * sinking (`GLCanvas3D::do_scale`). A value at or below zero, or the shown one, changes nothing.
   */
  setScale(object: number, instance: number, edit: ScaleEdit): Promise<PlaterLayout> {
    return this.#edit({ op: "setScale", object, instance, edit });
  }

  /** Sets one Size field in millimetres (`change_size_value`), scaling as `setScale` does. */
  setSize(object: number, instance: number, edit: ScaleEdit): Promise<PlaterLayout> {
    return this.#edit({ op: "setSize", object, instance, edit });
  }

  /**
   * Mirrors an instance along `axis` about its centre (the object menu's "Mirror",
   * `Selection::mirror`); its object's other instances follow, and each drops onto the bed unless
   * it stays sinking (`GLCanvas3D::do_mirror`).
   */
  mirror(object: number, instance: number, axis: Axis): Promise<PlaterLayout> {
    return this.#edit({ op: "mirror", object, instance, axis });
  }

  /**
   * "Add instance" (`Plater::increase_instances`): `num` copies of object `object`'s last instance,
   * each moved by 5% of the larger bed side from the previous. Rejects when an instance is not
   * printable.
   */
  increaseInstances(object: number, num = 1): Promise<PlaterLayout> {
    return this.#edit({ op: "increaseInstances", object, num });
  }

  /** "Remove instance" (`Plater::decrease_instances`): object `object`'s last `num` instances. */
  decreaseInstances(object: number, num = 1): Promise<PlaterLayout> {
    return this.#edit({ op: "decreaseInstances", object, num });
  }

  /**
   * The object menu's "Delete" (`Plater::priv::delete_object_from_model`): object `object` leaves the
   * model and its plates; later objects move up one index.
   */
  deleteObject(object: number): Promise<PlaterLayout> {
    return this.#edit({ op: "deleteObject", object });
  }

  /** "Delete" of one instance (`Plater::remove_selected`); a lone instance deletes its object. */
  deleteInstance(object: number, instance: number): Promise<PlaterLayout> {
    return this.#edit({ op: "deleteInstance", object, instance });
  }

  /** "Delete All" (`Plater::priv::delete_all_objects_from_model`): every object leaves; the plates stay. */
  deleteAllObjects(): Promise<PlaterLayout> {
    return this.#edit({ op: "deleteAllObjects" });
  }

  /** The plate menu's "Delete All" (`Selection::remove_curr_plate`) on the current plate. */
  deletePlateObjects(): Promise<PlaterLayout> {
    return this.#edit({ op: "deletePlateObjects" });
  }

  /**
   * "Set number of instances" (`Plater::set_number_of_copies`): instances added or removed to reach
   * `num` (0 to 1000); 0 removes the object unless it has a single instance.
   */
  setNumberOfCopies(object: number, num: number): Promise<PlaterLayout> {
    return this.#edit({ op: "setNumberOfCopies", object, num });
  }

  /** Appends a plate to the grid (`PartPlateList::create_plate`). */
  addPlate(): Promise<PlaterLayout> {
    return this.#edit({ op: "addPlate" });
  }

  /**
   * Deletes the plate at 0-based `index` with its instances' assignment; later plates and their
   * instances move up one place (`PartPlateList::delete_plate`). The sole plate stays.
   */
  deletePlate(index: number): Promise<PlaterLayout> {
    return this.#edit({ op: "deletePlate", index });
  }

  /**
   * Makes the plate at 0-based `index` the current plate (`PartPlateList::select_plate`), whose print
   * "Arrange all" reads its per-object skirt offset from.
   */
  selectPlate(index: number): Promise<PlaterLayout> {
    return this.#edit({ op: "selectPlate", index });
  }

  /**
   * Locks or unlocks the plate at 0-based `index` (`PartPlateList::lock_plate`). "Arrange all" leaves
   * a locked plate's instances where they are, and the plate's own arrange rejects.
   */
  lockPlate(index: number, locked: boolean): Promise<PlaterLayout> {
    return this.#edit({ op: "lockPlate", index, locked });
  }

  /**
   * The custom G-codes of the plate at 0-based `plate`, which the Preview's layer slider shows as its
   * ticks (`Model::get_curr_plate_custom_gcodes`, `IMSlider::SetTicksValues`), with the slider's mode
   * and `m_can_change_color` for that plate (`Preview::update_layers_slider_mode`).
   */
  async plateTicks(plate: number): Promise<PlateSliderTicks> {
    const view = await this.#call({ kind: "platerPlateTicks", sessionId: this.#sessionId, plate });
    return view as PlateSliderTicks;
  }

  /**
   * Replaces that plate's custom G-codes with the slider's whole set, as its commit does
   * (`EVT_CUSTOMEVT_TICKSCHANGED`, Plater.cpp:8195-8215). Only that plate's slice result is dropped.
   */
  setPlateTicks(plate: number, ticks: PlateTicks): Promise<PlaterLayout> {
    return this.#edit({ op: "setPlateTicks", plate, ticks });
  }

  /**
   * Arranges every plate, or with `plate` (0-based) that plate alone (`ArrangeJob`). Rejects with the
   * message when the project needs what is not ported; the plater then stays as it was.
   */
  arrange(settings: ArrangeSettings, plate?: number): Promise<PlaterLayout> {
    return this.#edit({ op: "arrange", plate, settings });
  }

  /** The arrange settings defaults, their app-config key and the options the popup offers. */
  async arrangeSettings(): Promise<ArrangeSettingsModel> {
    return (await this.#call({ kind: "platerArrangeSettings", sessionId: this.#sessionId })) as ArrangeSettingsModel;
  }

  /** `settings` as the arrange popup leaves them (`GLCanvas3D::_render_arrange_menu`). */
  async shownArrangeSettings(settings: ArrangeSettings): Promise<ArrangeSettings> {
    const request = { kind: "platerShownArrangeSettings", sessionId: this.#sessionId, settings } as const;
    return (await this.#call(request)) as ArrangeSettings;
  }

  /** Slices a 1-based plate like `AresSlicer.sliceProject` and reports status in order. Defaults to plate 1. */
  async slice(
    plate?: number,
    overrides: Record<string, string | string[]> = {},
    onStatus?: (status: SlicingStatus) => void,
  ): Promise<SliceResult> {
    return this.#call(worker.sliceRequest(this.#sessionId, plate, overrides), onStatus) as Promise<SliceResult>;
  }

  /** Slices `options.plate` like `AresSlicer.sliceWithProfiles` and reports status in order. */
  async sliceWithProfiles(
    catalog: string | PresetCatalog,
    selection: ProfileSelection | ProjectPresetSelection,
    options: ProfileSliceOptions,
    onStatus?: (status: SlicingStatus) => void,
  ): Promise<SliceResult> {
    const request = worker.presetRequest("platerSliceWithProfiles", this.#sessionId, catalog, selection, options);
    return this.#call({ ...request, plate: options.plate }, onStatus) as Promise<SliceResult>;
  }

  layerHeightBrushTexture(object: number): Promise<Uint8Array<ArrayBuffer>> {
    return this.#call({ kind: "platerLayerHeightTexture", sessionId: this.#sessionId, object }) as Promise<
      Uint8Array<ArrayBuffer>
    >;
  }

  editLayerHeightProfile(
    object: number,
    edit: LayerHeightProfileEdit,
    settings: LayerHeightProfileSettings,
  ): Promise<Float64Array<ArrayBuffer>> {
    const request = worker.layerHeightProfileRequest(this.#sessionId, object, edit, settings);
    return this.#call(request) as Promise<Float64Array<ArrayBuffer>>;
  }

  /** Saves the edited scene with the project's own presets. */
  async saveProject(overrides: Record<string, string | string[]> = {}): Promise<Uint8Array<ArrayBuffer>> {
    const request = worker.platerOverridesRequest("platerSaveProject", this.#sessionId, overrides);
    return this.#call(request) as Promise<Uint8Array<ArrayBuffer>>;
  }

  /** The Flushing volumes dialog's data, composed as the matching save composes the project. */
  async flushingVolumes(route: FlushingVolumesRoute<PresetCatalog>): Promise<FlushingVolumes> {
    return (await this.#call(worker.flushingVolumesRequest(this.#sessionId, route))) as FlushingVolumes;
  }

  /** Saves the edited scene with the selected presets and option edits. */
  async saveProjectWithProfiles(
    catalog: string | PresetCatalog,
    selection: ProfileSelection | ProjectPresetSelection,
    options: ProfileSliceOptions,
  ): Promise<Uint8Array<ArrayBuffer>> {
    const request = worker.presetRequest("platerSaveProjectWithProfiles", this.#sessionId, catalog, selection, options);
    return (await this.#call(request)) as Uint8Array<ArrayBuffer>;
  }

  /**
   * Makes the latest slice of plate `plate` (1-based) the toolpaths `AresSlicer.viewRange` and the
   * other view calls apply to, as switching plates reloads that plate's G-code preview
   * (`PartPlateList::get_current_slice_result`). Each plate's latest slice is kept until an edit.
   * Resolves `false` when the plate has no slice to show.
   */
  async preview(plate: number): Promise<boolean> {
    return (await this.#call({ kind: "platerPreview", sessionId: this.#sessionId, plate })) as boolean;
  }

  /**
   * Saves the model and plates as the requests sent before leave them
   * (`UndoRedo::StackImpl::take_snapshot`) and returns the snapshot's id.
   */
  takeSnapshot(): number {
    const snapshotId = this.#nextSnapshotId++;
    void this.#call({ kind: "platerTakeSnapshot", sessionId: this.#sessionId, snapshotId });
    return snapshotId;
  }

  /** Puts back a snapshot (`UndoRedo::StackImpl::load_snapshot`); every slice result is dropped as by an edit. */
  async loadSnapshot(snapshotId: number): Promise<PlaterLayout> {
    return (await this.#call({ kind: "platerLoadSnapshot", sessionId: this.#sessionId, snapshotId })) as PlaterLayout;
  }
  /** Releases snapshots no longer needed. */
  async dropSnapshots(snapshotIds: number[]): Promise<void> {
    await this.#call({ kind: "platerDropSnapshots", sessionId: this.#sessionId, snapshotIds });
  }
  /** Releases the worker's session. */
  async free(): Promise<void> {
    await this.#call({ kind: "platerFree", sessionId: this.#sessionId });
  }

  /** Applies a filament choice to the scene ids in selection order. */
  setFilament(targets: readonly FilamentTarget[], slot: number, count: number): Promise<PlaterLayout> {
    return this.#edit({ op: "setFilament", targets, slot, count });
  }

  /** Changes one filament cell; an object choice clears all of its volume overrides. */
  setFilamentCell(target: FilamentTarget, slot: number, count: number): Promise<PlaterLayout> {
    return this.#edit({ op: "setFilamentCell", target, slot, count });
  }
  setObjectSupport(object: number, enabled: boolean | undefined): Promise<PlaterLayout> {
    return this.#edit({ op: "setObjectSupport", object, enabled });
  }
  #instanceQuery<T>(kind: worker.InstanceQuery, object: number, instance: number): Promise<T> {
    return this.#call({ kind, sessionId: this.#sessionId, object, instance }) as Promise<T>;
  }
  async #edit(edit: PlaterEdit): Promise<PlaterLayout> {
    return (await this.#call({ kind: "platerEdit", sessionId: this.#sessionId, edit })) as PlaterLayout;
  }
}
