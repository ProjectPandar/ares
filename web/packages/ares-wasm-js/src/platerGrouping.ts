import { PlaterSessionHandle } from "./platerSessionHandle.js";
import type { PlaterEdit } from "./protocol.js";
import type { PresetCatalog } from "./presetCatalog.js";
import type {
  PlatePictures,
  FilamentTarget,
  FlushingVolumes,
  FlushingVolumesRoute,
  LayerHeightProfileEdit,
  LayerHeightProfileEditResult,
  LayerHeightProfileSettings,
  PlaterLayout,
  ProfileSelection,
  ProfileSliceOptions,
  ProjectPresetSelection,
} from "./types.js";
import * as worker from "./workerClient.js";

/** A plate's filament grouping, as its 3MF plate config holds it. */
export interface PlateFilamentGrouping {
  /** `filament_map_mode`: "Auto For Flush", "Auto For Match", "Manual" or "Nozzle Manual". */
  mode: string;
  /** The plate's own `filament_map`: 1-based nozzle per filament, 1 being the left nozzle. */
  maps: number[] | null;
  /** The 1-based filaments the plate's objects use (`PartPlate::get_extruders(true)`). */
  used: number[];
}

/** A plater session's per-plate filament grouping (`FilamentMapDialog` from a plate's icon). */
export class PlaterGroupingMethods extends PlaterSessionHandle {
  protected constructor(...args: ConstructorParameters<typeof PlaterSessionHandle>) {
    super(...args);
  }

  /**
   * The grouping the dialog opens on for the plate at 0-based `index`
   * (`Plater::open_filament_map_setting_dialog`); a plate whose file has no mode is "Auto For Flush".
   */
  async plateFilamentGrouping(index: number): Promise<PlateFilamentGrouping> {
    return (await this.request({
      kind: "platerPlateFilamentGrouping",
      sessionId: this.sessionId,
      index,
    })) as PlateFilamentGrouping;
  }

  /**
   * The dialog's OK on the plate at 0-based `index`: `mode`, with `maps` for "Manual". A changed
   * mode clears the plate's maps (`PartPlate::set_filament_map_mode`). Resolves whether the grouping
   * changed; a change drops that plate's slice result alone, and is not a snapshot.
   */
  async setPlateFilamentGrouping(index: number, mode: string, maps?: readonly number[]): Promise<boolean> {
    const request = {
      kind: "platerSetPlateFilamentGrouping",
      sessionId: this.sessionId,
      index,
      mode,
      maps,
    } as const;
    return (await this.request(request)) as boolean;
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
    return this.platerEdit({ op: "setFilament", targets, slot, count });
  }

  /** Changes one filament cell; an object choice clears all of its volume overrides. */
  setFilamentCell(target: FilamentTarget, slot: number, count: number): Promise<PlaterLayout> {
    return this.platerEdit({ op: "setFilamentCell", target, slot, count });
  }
  /** Color Painting's Remap on scene object `object`: `targets[i]` is filament `i + 1`'s target. */
  remapFilaments(object: number, targets: readonly number[]): Promise<PlaterLayout> {
    return this.platerEdit({ op: "remapFilaments", object, targets });
  }
  setObjectSupport(object: number, enabled: boolean | undefined): Promise<PlaterLayout> {
    return this.platerEdit({ op: "setObjectSupport", object, enabled });
  }

  protected async platerEdit(edit: PlaterEdit): Promise<PlaterLayout> {
    return (await this.request({ kind: "platerEdit", sessionId: this.sessionId, edit })) as PlaterLayout;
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

  /** Saves the edited scene with the project's own presets. */
  async saveProject(
    overrides: Record<string, string | string[]> = {},
    pictures?: PlatePictures,
  ): Promise<Uint8Array<ArrayBuffer>> {
    const request = worker.platerOverridesRequest("platerSaveProject", this.sessionId, overrides, pictures);
    return this.request(request) as Promise<Uint8Array<ArrayBuffer>>;
  }

  /** The Flushing volumes dialog's data, composed as the matching save composes the project. */
  async flushingVolumes(route: FlushingVolumesRoute<PresetCatalog>): Promise<FlushingVolumes> {
    return (await this.request(worker.flushingVolumesRequest(this.sessionId, route))) as FlushingVolumes;
  }

  /** Saves the edited scene with the selected presets and option edits. */
  async saveProjectWithProfiles(
    catalog: string | PresetCatalog,
    selection: ProfileSelection | ProjectPresetSelection,
    options: ProfileSliceOptions,
    pictures?: PlatePictures,
  ): Promise<Uint8Array<ArrayBuffer>> {
    const request = worker.presetRequest(
      "platerSaveProjectWithProfiles",
      this.sessionId,
      catalog,
      selection,
      options,
      pictures,
    );
    return (await this.request(request)) as Uint8Array<ArrayBuffer>;
  }
}
