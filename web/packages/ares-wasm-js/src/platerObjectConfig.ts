import { PlaterGroupingMethods } from "./platerGrouping.js";
import type { PlaterEdit } from "./protocol.js";
import type { PlaterLayout } from "./types.js";

/** The object tab's edits of a model object's config (`TabPrintModel`, Tab.cpp:3927-4055). */
export class PlaterObjectConfigMethods extends PlaterGroupingMethods {
  /**
   * Sets an object tab key on the object at `object` from its Orca-serialized `value`, or erases
   * it with `undefined` (`TabPrintModel::on_value_change`). A set key is kept even when it equals
   * the inherited value.
   */
  setObjectOption(object: number, key: string, value: string | undefined): Promise<PlaterLayout> {
    return this.#edit({ op: "setObjectOption", object, key, value });
  }

  /** Erases every object tab key of the object (`TabPrintModel::reset_model_config`). */
  resetObjectOptions(object: number): Promise<PlaterLayout> {
    return this.#edit({ op: "resetObjectOptions", object });
  }

  setObjectSupport(object: number, enabled: boolean | undefined): Promise<PlaterLayout> {
    return this.#edit({ op: "setObjectSupport", object, enabled });
  }

  async #edit(edit: PlaterEdit): Promise<PlaterLayout> {
    return (await this.request({ kind: "platerEdit", sessionId: this.sessionId, edit })) as PlaterLayout;
  }
}
