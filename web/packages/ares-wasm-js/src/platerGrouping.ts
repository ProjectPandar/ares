import type { RequestBody } from "./protocol.js";

type Call = (body: RequestBody) => Promise<unknown>;

/** A plate's filament grouping, as its 3MF plate config holds it. */
export interface PlateFilamentGrouping {
  /** `filament_map_mode`: "Auto For Flush", "Auto For Match", "Manual" or "Nozzle Manual". */
  mode: string;
  /** The plate's own `filament_map`: 1-based nozzle per filament, 1 being the left nozzle. */
  maps: number[] | null;
  /** The 1-based filaments the plate's objects use (`PartPlate::get_extruders(true)`). */
  used: number[];
}

/** A plater session's per-plate filament grouping (`FilamentMapDialog` from a plate's icon). */
export class PlaterGroupingMethods {
  readonly #call: Call;
  readonly #sessionId: number;

  protected constructor(call: Call, sessionId: number) {
    this.#call = call;
    this.#sessionId = sessionId;
  }

  /**
   * The grouping the dialog opens on for the plate at 0-based `index`
   * (`Plater::open_filament_map_setting_dialog`); a plate whose file has no mode is "Auto For Flush".
   */
  async plateFilamentGrouping(index: number): Promise<PlateFilamentGrouping> {
    return (await this.#call({
      kind: "platerPlateFilamentGrouping",
      sessionId: this.#sessionId,
      index,
    })) as PlateFilamentGrouping;
  }

  /**
   * The dialog's OK on the plate at 0-based `index`: `mode`, with `maps` for "Manual". A changed
   * mode clears the plate's maps (`PartPlate::set_filament_map_mode`). Resolves whether the grouping
   * changed; a change drops that plate's slice result alone, and is not a snapshot.
   */
  async setPlateFilamentGrouping(index: number, mode: string, maps?: readonly number[]): Promise<boolean> {
    const request = { kind: "platerSetPlateFilamentGrouping", sessionId: this.#sessionId, index, mode, maps } as const;
    return (await this.#call(request)) as boolean;
  }
}
