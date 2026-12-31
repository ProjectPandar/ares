import type { PlateSliderTicks, PlateTicks, TickType } from "./layerTicks.js";
import { PlaterTextureDisplacementMethods } from "./platerTextureDisplacement.js";
import type { PlaterSessionHandle } from "./platerSessionHandle.js";
import type { PlaterLayout, PlateTicksSettings } from "./types.js";
import * as worker from "./workerClient.js";

/**
 * A plater session's layer slider ticks: the plate's custom G-codes with the slider state the
 * Preview computes for it, and the slider's commit. `PlaterSession` extends this, as it extends the
 * plate's grouping methods, so a tick change travels the session's own worker channel.
 */
export class PlaterTicks extends PlaterTextureDisplacementMethods {
  protected constructor(...args: ConstructorParameters<typeof PlaterSessionHandle>) {
    super(...args);
  }

  /**
   * That plate's (0-based) custom G-codes with the mode and the "can change filament" of the layer
   * slider over it (`SetTicksValues` after `Preview::update_layers_slider_mode`, GUI_Preview.cpp:498-543).
   */
  async plateTicks(plate: number, settings?: PlateTicksSettings): Promise<PlateSliderTicks> {
    const view = await this.request(worker.plateTicksRequest(this.sessionId, plate, settings));
    return view as PlateSliderTicks;
  }

  /**
   * Replaces that plate's custom G-codes with the slider's whole set, as its commit does
   * (`EVT_CUSTOMEVT_TICKSCHANGED`, Plater.cpp:8195-8215). Only that plate's slice result is dropped.
   */
  async setPlateTicks(plate: number, ticks: PlateTicks, eventType?: TickType): Promise<PlaterLayout> {
    const edit = { op: "setPlateTicks", plate, ticks, eventType } as const;
    return (await this.request({ kind: "platerEdit", sessionId: this.sessionId, edit })) as PlaterLayout;
  }
}
