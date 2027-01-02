import { PlaterFileExportMethods } from "./platerFileExportMethods.js";
import type { PlaterSessionHandle } from "./platerSessionHandle.js";
import type { PresetCatalog } from "./presetCatalog.js";
import type { SliceResult } from "./toolpaths.js";
import type { PlatePictures } from "./types.js";
import type {
  FlushingVolumes,
  FlushingVolumesRoute,
  ProfileSelection,
  ProfileSliceOptions,
  ProjectPresetSelection,
  PublishedExportRoute,
  PublishedMaterialEntry,
  SlicingStatus,
  WindowStlExportResult,
  WindowStlTarget,
} from "./types.js";
import * as worker from "./workerClient.js";

/** Slicing, preview and window save/export methods of a plater session. */
export class PlaterSliceExportMethods extends PlaterFileExportMethods {
  protected constructor(...args: ConstructorParameters<typeof PlaterSessionHandle>) {
    super(...args);
  }

  /** Slices a 1-based plate like `AresSlicer.sliceProject` and reports status in order. Defaults to plate 1. */
  async slice(
    plate?: number,
    overrides: Record<string, string | string[]> = {},
    onStatus?: (status: SlicingStatus) => void,
  ): Promise<SliceResult> {
    return this.request(worker.sliceRequest(this.sessionId, plate, overrides), onStatus) as Promise<SliceResult>;
  }

  /** Slices `options.plate` like `AresSlicer.sliceWithProfiles` and reports status in order. */
  async sliceWithProfiles(
    catalog: string | PresetCatalog,
    selection: ProfileSelection | ProjectPresetSelection,
    options: ProfileSliceOptions,
    onStatus?: (status: SlicingStatus) => void,
  ): Promise<SliceResult> {
    const request = worker.presetRequest("platerSliceWithProfiles", this.sessionId, catalog, selection, options);
    return this.request({ ...request, plate: options.plate }, onStatus) as Promise<SliceResult>;
  }

  /** Window STL export (`Plater::export_stl`): null targets exports all objects. */
  async exportStl(
    targets: readonly WindowStlTarget[] | null,
    multiStls = false,
    selection: readonly WindowStlTarget[] | null = targets,
  ): Promise<WindowStlExportResult> {
    return (await this.request({
      kind: "platerExportStl",
      sessionId: this.sessionId,
      targetsJson: targets === null ? null : JSON.stringify(targets),
      selectionJson: selection === null ? null : JSON.stringify(selection),
      multiStls,
    })) as WindowStlExportResult;
  }
  /** Window DRC export (`Plater::export_stl` with `FT_DRC`): null targets exports all objects. */
  async exportDrc(
    targets: readonly WindowStlTarget[] | null,
    multiDrcs = false,
    selection: readonly WindowStlTarget[] | null = targets,
    bits = 0,
  ): Promise<WindowStlExportResult> {
    return (await this.request({
      kind: "platerExportDrc",
      sessionId: this.sessionId,
      targetsJson: targets === null ? null : JSON.stringify(targets),
      selectionJson: selection === null ? null : JSON.stringify(selection),
      multiDrcs,
      bits,
    })) as WindowStlExportResult;
  }
  /** Saves the edited scene with the project's own presets. */
  async saveProject(
    overrides: Record<string, string | string[]> = {},
    pictures?: PlatePictures,
  ): Promise<Uint8Array<ArrayBuffer>> {
    const request = worker.platerOverridesRequest("platerSaveProject", this.sessionId, overrides, pictures);
    return this.request(request) as Promise<Uint8Array<ArrayBuffer>>;
  }
  /** File > Export Generic 3MF: the project archive with one unsplit root model. */
  async exportGeneric3mf(
    overrides: Record<string, string | string[]> = {},
    pictures?: PlatePictures,
  ): Promise<Uint8Array<ArrayBuffer>> {
    const request = worker.platerOverridesRequest("platerExportGeneric3mf", this.sessionId, overrides, pictures);
    return this.request(request) as Promise<Uint8Array<ArrayBuffer>>;
  }
  /** Generic 3MF export composed with the selected presets. */
  async exportGeneric3mfWithProfiles(
    catalog: string | PresetCatalog,
    selection: ProfileSelection | ProjectPresetSelection,
    options: ProfileSliceOptions,
    pictures?: PlatePictures,
  ): Promise<Uint8Array<ArrayBuffer>> {
    const request = worker.presetRequest(
      "platerExportGeneric3mfWithProfiles",
      this.sessionId,
      catalog,
      selection,
      options,
      pictures,
    );
    return this.request(request) as Promise<Uint8Array<ArrayBuffer>>;
  }
  /** The Flushing volumes dialog's data, composed as the matching save composes the project. */
  async flushingVolumes(route: FlushingVolumesRoute<PresetCatalog>): Promise<FlushingVolumes> {
    return (await this.request(worker.flushingVolumesRequest(this.sessionId, route))) as FlushingVolumes;
  }

  /** Zero-based filament slots the Publish dialog offers (`PublishSettingsDialog.cpp:383-484`). */
  async publishUsedFilamentSlots(): Promise<number[]> {
    return (await this.request({
      kind: "platerPublishUsedFilamentSlots",
      sessionId: this.sessionId,
    })) as number[];
  }

  /** Window Publish 3MF: writes the published archive with the project's own or selected presets. */
  async exportPublished3mf(
    route: PublishedExportRoute<PresetCatalog>,
    publishedKeys: readonly string[],
    materialEntries: readonly PublishedMaterialEntry[],
    pictures?: PlatePictures,
  ): Promise<Uint8Array<ArrayBuffer>> {
    const request = worker.publishedExportRequest(this.sessionId, route, publishedKeys, materialEntries, pictures);
    return (await this.request(request)) as Uint8Array<ArrayBuffer>;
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

  /**
   * Makes the latest slice of plate `plate` (1-based) the toolpaths `AresSlicer.viewRange` and the
   * other view calls apply to, as switching plates reloads that plate's G-code preview
   * (`PartPlateList::get_current_slice_result`). Each plate's latest slice is kept until an edit.
   * Resolves `false` when the plate has no slice to show.
   */
  async preview(plate: number): Promise<boolean> {
    return (await this.request({ kind: "platerPreview", sessionId: this.sessionId, plate })) as boolean;
  }
}
