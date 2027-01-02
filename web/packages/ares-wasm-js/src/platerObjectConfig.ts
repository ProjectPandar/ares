import { PlaterPrintSettingsMethods } from "./platerPrintSettings.js";
import type { PresetCatalog } from "./presetCatalog.js";
import type {
  PlaterLayout,
  ProcessSettingsClipboard,
  ProfileSelection,
  ProjectPresetSelection,
  ProfileSliceOptions,
} from "./types.js";

export interface SmoothMeshResult {
  layout: PlaterLayout;
  notice: string | null;
}

/** The object tab's edits of a model object's config (`TabPrintModel`, Tab.cpp:3927-4055). */
export class PlaterObjectConfigMethods extends PlaterPrintSettingsMethods {
  /**
   * Sets an object tab key on the object at `object` from its Orca-serialized `value`, or erases
   * it with `undefined` (`TabPrintModel::on_value_change`). A set key is kept even when it equals
   * the inherited value.
   */
  setObjectOption(object: number, key: string, value: string | undefined): Promise<PlaterLayout> {
    return this.edit({ op: "setObjectOption", object, key, value });
  }

  /** Erases every object tab key of the object (`TabPrintModel::reset_model_config`). */
  resetObjectOptions(object: number): Promise<PlaterLayout> {
    return this.edit({ op: "resetObjectOptions", object });
  }

  setObjectSupport(object: number, enabled: boolean | undefined): Promise<PlaterLayout> {
    return this.edit({ op: "setObjectSupport", object, enabled });
  }

  /** Sets a part tab key on the volume at `volume` of the object at `object`, or erases it. */
  setVolumeOption(object: number, volume: number, key: string, value: string | undefined): Promise<PlaterLayout> {
    return this.edit({ op: "setVolumeOption", object, volume, key, value });
  }

  /** Erases every part tab key of the volume (`TabPrintModel::reset_model_config`). */
  resetVolumeOptions(object: number, volume: number): Promise<PlaterLayout> {
    return this.edit({ op: "resetVolumeOptions", object, volume });
  }

  /** `ObjectList::layers_editing`: adds the first `{0, 2}` range when there is none. */
  layersEditing(object: number): Promise<PlaterLayout> {
    return this.edit({ op: "layersEditing", object });
  }

  editLayerRangeBounds(
    object: number,
    oldMin: number,
    oldMax: number,
    newMin: number,
    newMax: number,
  ): Promise<PlaterLayout> {
    return this.edit({ op: "editLayerRangeBounds", object, oldMin, oldMax, newMin, newMax });
  }

  /** Core bounds rule: returns the new range, or null when the edit is refused. */
  async planLayerRangeBoundEdit(
    range: { min: number; max: number },
    side: "min" | "max",
    value: number,
  ): Promise<[number, number] | null> {
    return (await this.request({
      kind: "platerLayerRangePlan",
      op: "editLayerRangeBound",
      min: range.min,
      max: range.max,
      side,
      value,
    })) as [number, number] | null;
  }

  /** Whether "+" can add a range after `range` (same plan as the edit). */
  async canAddLayerRangeAfterCurrent(object: number, minZ: number, maxZ: number): Promise<boolean> {
    return (await this.request({
      kind: "platerLayerRangePlan",
      sessionId: this.sessionId,
      op: "canAddLayerRangeAfterCurrent",
      object,
      minZ,
      maxZ,
    })) as boolean;
  }

  addLayerRangeAfterCurrent(object: number, minZ: number, maxZ: number): Promise<PlaterLayout> {
    return this.edit({ op: "addLayerRangeAfterCurrent", object, minZ, maxZ });
  }

  deleteLayerRange(object: number, minZ: number, maxZ: number): Promise<PlaterLayout> {
    return this.edit({ op: "deleteLayerRange", object, minZ, maxZ });
  }

  deleteAllLayerRanges(object: number): Promise<PlaterLayout> {
    return this.edit({ op: "deleteAllLayerRanges", object });
  }

  setLayerRangeOption(
    object: number,
    minZ: number,
    maxZ: number,
    key: string,
    value: string | undefined,
  ): Promise<PlaterLayout> {
    return this.edit({ op: "setLayerRangeOption", object, minZ, maxZ, key, value });
  }

  resetLayerRangeOptions(object: number, minZ: number, maxZ: number): Promise<PlaterLayout> {
    return this.edit({ op: "resetLayerRangeOptions", object, minZ, maxZ });
  }

  copyLayerRanges(object: number, ranges?: [number, number][]): Promise<PlaterLayout> {
    return this.edit({ op: "copyLayerRanges", object, ranges });
  }

  pasteLayerRanges(object: number): Promise<PlaterLayout> {
    return this.edit({ op: "pasteLayerRanges", object });
  }

  /**
   * Whether the object menu shows Flush Options for the object at `object`: the current plate holds the
   * object and uses more than one filament (`append_menu_items_flush_options`, GUI_Factories.cpp:1203-1216).
   */
  async showsFlushOptions(object: number): Promise<boolean> {
    return (await this.request({ kind: "platerShowsFlushOptions", sessionId: this.sessionId, object })) as boolean;
  }

  /** ObjectList::copy_settings_to_clipboard: the application clipboard value. */
  async copyProcessSettings(object: number, volume: number | null = null): Promise<ProcessSettingsClipboard> {
    return (await this.request({
      kind: "platerCopyProcessSettings",
      sessionId: this.sessionId,
      object,
      volume,
    })) as ProcessSettingsClipboard;
  }

  /** `ObjectList::smooth_mesh`: the layout plus the first broken-part notice, if any. */
  smoothMesh(object: number, volume: number | null, keepPainting: boolean): Promise<SmoothMeshResult> {
    return this.edit<SmoothMeshResult>({ op: "smoothMesh", object, volume, keepPainting });
  }

  /** ObjectList::paste_settings_into_list: snapshot owned by the caller; returns the new layout. */
  async pasteProcessSettings(
    targets: readonly (readonly [number, number | null])[],
    clipboard: ProcessSettingsClipboard,
    catalog: string | PresetCatalog,
    selection: ProfileSelection | ProjectPresetSelection,
    options: ProfileSliceOptions,
  ): Promise<{ changed: boolean; layout: PlaterLayout }> {
    const ref = typeof catalog === "string" ? catalog : catalog.workerId;
    return (await this.request({
      kind: "platerPasteProcessSettings",
      sessionId: this.sessionId,
      targets,
      clipboard,
      catalog: ref,
      selection: JSON.stringify(selection),
      options: JSON.stringify(options),
    })) as { changed: boolean; layout: PlaterLayout };
  }
}
