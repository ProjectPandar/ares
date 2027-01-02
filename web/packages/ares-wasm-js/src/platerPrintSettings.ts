import { PlaterSpiralVaseMethods } from "./platerSpiralVase.js";
import type { PlatePrintSettingsResult } from "./types.js";

/** A plater session's Plate Settings bed type and print sequence rows. */
export class PlaterPrintSettingsMethods extends PlaterSpiralVaseMethods {
  /**
   * `Plater::open_platesettings_dialog` OK: writes the plate's `bed_type` and `print_sequence`;
   * `undefined` is "Same as Global" and erases the key. Returns the new scene layout and whether
   * either REAL value changed.
   */
  async setPlatePrintSettings(
    index: number,
    bedType: string | undefined,
    sequence: "by layer" | "by object" | undefined,
  ): Promise<PlatePrintSettingsResult> {
    const globalOverrides = await this.globalOverrides();
    return (await this.request({
      kind: "platerSetPlatePrintSettings",
      sessionId: this.sessionId,
      index,
      bedType,
      sequence,
      ...(globalOverrides === undefined ? {} : { globalOverrides }),
    })) as PlatePrintSettingsResult;
  }
}
