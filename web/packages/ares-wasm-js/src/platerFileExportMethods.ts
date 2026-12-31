import type { PresetCatalog } from "./presetCatalog.js";
import type { PlatePictures, ProfileSelection, ProfileSliceOptions, ProjectPresetSelection } from "./types.js";
import { PlaterNozzleCountMethods } from "./platerNozzleCount.js";
import type { PlaterSessionHandle } from "./platerSessionHandle.js";
import * as worker from "./workerClient.js";

/** Window file exports that use the session's retained per-plate slice snapshots. */
export class PlaterFileExportMethods extends PlaterNozzleCountMethods {
  protected constructor(...args: ConstructorParameters<typeof PlaterSessionHandle>) {
    super(...args);
  }

  /**
   * Window sliced-file export (`Plater::export_gcode_3mf`): packages the retained
   * slice snapshots of the 1-based `plateIds` with the window config and G-code.
   */
  async exportSlicedFile(
    plateIds: readonly number[],
    gcodes: readonly Uint8Array[],
    overrides: Record<string, string | string[]> = {},
    pictures?: PlatePictures,
  ): Promise<Uint8Array<ArrayBuffer>> {
    const request = worker.platerOverridesRequest("platerExportSliced", this.sessionId, overrides, pictures);
    return (await this.request({
      ...request,
      plateIds: [...plateIds],
      gcodes: gcodes.map((gcode) => gcode.slice()),
    })) as Uint8Array<ArrayBuffer>;
  }

  /** The window sliced-file export with the settings of the selected presets. */
  async exportSlicedFileWithProfiles(
    catalog: string | PresetCatalog,
    selection: ProfileSelection | ProjectPresetSelection,
    options: ProfileSliceOptions,
    plates: { ids: readonly number[]; gcodes: readonly Uint8Array[] },
    pictures?: PlatePictures,
  ): Promise<Uint8Array<ArrayBuffer>> {
    const request = worker.presetRequest(
      "platerExportSlicedWithProfiles",
      this.sessionId,
      catalog,
      selection,
      options,
      pictures,
    );
    return (await this.request({
      ...request,
      plateIds: [...plates.ids],
      gcodes: plates.gcodes.map((gcode) => gcode.slice()),
    })) as Uint8Array<ArrayBuffer>;
  }
}
