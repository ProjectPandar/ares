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

  /**
   * Whether the object menu shows Flush Options for the object at `object`: the current plate holds the
   * object and uses more than one filament (`append_menu_items_flush_options`, GUI_Factories.cpp:1203-1216).
   */
  async showsFlushOptions(object: number): Promise<boolean> {
    return (await this.request({ kind: "platerShowsFlushOptions", sessionId: this.sessionId, object })) as boolean;
  }
}
