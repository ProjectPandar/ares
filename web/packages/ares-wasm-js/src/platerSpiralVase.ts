import { PlaterSequenceMethods } from "./platerSequences.js";
import type { PlateSpiralMode, PlaterLayout } from "./types.js";

/** A plater session's per-plate spiral-vase mode (`PartPlate.cpp:423-440,575-596`; `PlateSettingsDialog.cpp:455-459,629-640`). */
export class PlaterSpiralVaseMethods extends PlaterSequenceMethods {
  /** The plate's own choice, its effective mode and the spiral-mode notice text. */
  async plateSpiralMode(index: number): Promise<PlateSpiralMode> {
    const globalOverrides = await this.globalOverrides();
    return (await this.request({
      kind: "platerPlateSpiralMode",
      sessionId: this.sessionId,
      index,
      ...(globalOverrides === undefined ? {} : { globalOverrides }),
    })) as PlateSpiralMode;
  }

  /**
   * `PartPlate::set_spiral_vase_mode`: `undefined` erases the plate key, `true` enables (no-op when
   * already effective), `false` disables. Returns the new layout only when the plate changed.
   */
  async setPlateSpiralMode(index: number, value: boolean | undefined): Promise<PlaterLayout | null> {
    const globalOverrides = await this.globalOverrides();
    return (await this.request({
      kind: "platerSetPlateSpiralMode",
      sessionId: this.sessionId,
      index,
      value,
      ...(globalOverrides === undefined ? {} : { globalOverrides }),
    })) as PlaterLayout | null;
  }
}
