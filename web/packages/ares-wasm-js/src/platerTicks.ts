import type { PlateSliderTicks, PlateTicks } from "./layerTicks.js";
import type { PlaterEdit, RequestBody } from "./protocol.js";
import type { PlaterLayout, SlicingStatus } from "./types.js";

/** One worker request of a plater session, as `AresSlicer.createPlaterSession` hands it over. */
export type Call = (body: RequestBody, onStatus?: (status: SlicingStatus) => void) => Promise<unknown>;

/**
 * A plater session's layer slider ticks, over the session's own worker channel:
 * the plate's custom G-codes with the slider state the Preview computes for it,
 * and the slider's commit. `PlaterSession` extends this and sends its own edits
 * through `edit`, as a tick change is one plater edit.
 */
export class PlaterTicks {
  protected readonly call: Call;
  protected readonly sessionId: number;

  /** @internal */
  constructor(call: Call, sessionId: number) {
    this.call = call;
    this.sessionId = sessionId;
  }

  /**
   * That plate's (0-based) custom G-codes with the mode and the "can change filament" of the layer
   * slider over it (`SetTicksValues` after `Preview::update_layers_slider_mode`, GUI_Preview.cpp:498-543).
   */
  async plateTicks(plate: number): Promise<PlateSliderTicks> {
    const view = await this.call({ kind: "platerPlateTicks", sessionId: this.sessionId, plate });
    return view as PlateSliderTicks;
  }

  /**
   * Replaces that plate's custom G-codes with the slider's whole set, as its commit does
   * (`EVT_CUSTOMEVT_TICKSCHANGED`, Plater.cpp:8195-8215). Only that plate's slice result is dropped.
   */
  setPlateTicks(plate: number, ticks: PlateTicks): Promise<PlaterLayout> {
    return this.edit({ op: "setPlateTicks", plate, ticks });
  }

  /** One edit on the session, resolving to the new layout. */
  protected async edit(edit: PlaterEdit): Promise<PlaterLayout> {
    return (await this.call({ kind: "platerEdit", sessionId: this.sessionId, edit })) as PlaterLayout;
  }
}
