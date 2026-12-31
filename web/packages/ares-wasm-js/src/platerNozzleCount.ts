import type { NozzleCountDialog, NozzleCountOperation, NozzleCountState, NozzleVolumeType } from "./nozzleCount.js";
import { PlaterObjectConfigMethods } from "./platerObjectConfig.js";
import type { PlaterSessionHandle } from "./platerSessionHandle.js";
import type { PlaterSession } from "./platerSession.js";
import type { OptionMap } from "./types.js";

/**
 * A plater session's sidebar nozzle count, the edited printer's `extruder_nozzle_stats`
 * (Widgets/MultiNozzleSync.cpp). `volumeTypes` is each extruder's current `nozzle_volume_type`.
 */
export class PlaterNozzleCountMethods extends PlaterObjectConfigMethods {
  protected constructor(...args: ConstructorParameters<typeof PlaterSessionHandle>) {
    super(...args);
  }

  /** The seed on a printer load (Tab.cpp:6512-6520) from `printer` options, or the project's own printer. */
  async seedNozzleStats(volumeTypes: readonly string[], printer?: OptionMap): Promise<NozzleCountState> {
    return (await this.#nozzleCount({
      op: "seed",
      printer: printer && JSON.stringify(printer),
      volumeTypes: JSON.stringify(volumeTypes),
    })) as NozzleCountState;
  }

  /** Keeps the stats of the session this one replaces without a printer load. */
  async inheritNozzleStats(previous: PlaterSession): Promise<void> {
    await this.#nozzleCount({ op: "inherit", previous: previous.sessionId });
  }

  /** The cards' state, or null before the session's seed. */
  async nozzleCountState(volumeTypes: readonly string[]): Promise<NozzleCountState | null> {
    return (await this.#nozzleCount({
      op: "state",
      volumeTypes: JSON.stringify(volumeTypes),
    })) as NozzleCountState | null;
  }

  /** The dialog of the 0-based `extruder`'s edit button, or null where upstream opens none. */
  async nozzleCountDialog(extruder: number, volumeTypes: readonly string[]): Promise<NozzleCountDialog | null> {
    return (await this.#nozzleCount({
      op: "dialog",
      extruder,
      volumeTypes: JSON.stringify(volumeTypes),
    })) as NozzleCountDialog | null;
  }

  /** The dialog's Confirm. */
  async setNozzleCounts(dialog: NozzleCountDialog, volumeTypes: readonly string[]): Promise<NozzleCountState> {
    return (await this.#nozzleCount({
      op: "set",
      dialog: JSON.stringify(dialog),
      volumeTypes: JSON.stringify(volumeTypes),
    })) as NozzleCountState;
  }

  /** The count carry-over after `extruder`'s flow switched to its entry of `volumeTypes` (Tab.cpp:8678-8690). */
  async switchNozzleVolume(
    extruder: number,
    volumeTypes: readonly string[],
    recalculate: boolean,
  ): Promise<NozzleCountState> {
    return (await this.#nozzleCount({
      op: "switch",
      extruder,
      volumeTypes: JSON.stringify(volumeTypes),
      recalculate,
    })) as NozzleCountState;
  }

  /** A count choice in the dialog and its error check (MultiNozzleSync.cpp:161-184). */
  async chooseNozzleCount(dialog: NozzleCountDialog, volumeType: NozzleVolumeType, count: number) {
    return (await this.request({
      kind: "chooseNozzleCount",
      dialog: JSON.stringify(dialog),
      volumeType,
      count,
    })) as NozzleCountDialog;
  }

  #nozzleCount(operation: NozzleCountOperation) {
    return this.request({ kind: "platerNozzleCount", sessionId: this.sessionId, operation });
  }
}
