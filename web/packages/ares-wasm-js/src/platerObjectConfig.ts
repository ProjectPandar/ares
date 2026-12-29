import { PlaterSpiralVaseMethods } from "./platerSpiralVase.js";
import type { PlaterLayout } from "./types.js";

/** The object tab's edits of a model object's config (`TabPrintModel`, Tab.cpp:3927-4055). */
export class PlaterObjectConfigMethods extends PlaterSpiralVaseMethods {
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
    return this.edit({
      op: "editLayerRangeBounds",
      object,
      oldMin,
      oldMax,
      newMin,
      newMax,
    });
  }

  editLayerRangeMin(object: number, oldMin: number, oldMax: number, minZ: number): Promise<PlaterLayout> {
    return this.edit({ op: "editLayerRangeMin", object, oldMin, oldMax, minZ });
  }

  editLayerRangeMax(object: number, oldMin: number, oldMax: number, maxZ: number): Promise<PlaterLayout> {
    return this.edit({ op: "editLayerRangeMax", object, oldMin, oldMax, maxZ });
  }

  editLayerRangeHeight(object: number, minZ: number, maxZ: number, layerHeight: number): Promise<PlaterLayout> {
    return this.edit({
      op: "editLayerRangeHeight",
      object,
      minZ,
      maxZ,
      layerHeight,
    });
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
    return this.edit({
      op: "setLayerRangeOption",
      object,
      minZ,
      maxZ,
      key,
      value,
    });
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
    return (await this.request({
      kind: "platerShowsFlushOptions",
      sessionId: this.sessionId,
      object,
    })) as boolean;
  }
}
