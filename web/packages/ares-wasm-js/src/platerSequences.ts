import type { PlaterSessionHandle } from "./platerSessionHandle.js";
import { PlaterTicks } from "./platerTicks.js";

/** One other-layers range of a plate's filament sequences (`LayerPrintSequence`). */
export interface LayerSequence {
  /** The first layer of the range, from 2. */
  begin: number;
  /** The last layer; `2147483646` (`MAX_LAYER_VALUE`) is the dialog's "End". */
  end: number;
  /** The 1-based filaments in print order. */
  order: number[];
}

/** A plate's own filament sequences, as its 3MF plate config holds them; an empty list is Auto. */
export interface PlateFilamentSequences {
  /** `first_layer_print_sequence`: the 1-based filaments in print order. */
  firstLayer: number[];
  /** `other_layers_print_sequence`, split into its `other_layers_print_sequence_nums` ranges. */
  otherLayers: LayerSequence[];
}

/** A plater session's per-plate filament sequences (`PlateSettingsDialog` from a plate's icon). */
export class PlaterSequenceMethods extends PlaterTicks {
  protected constructor(...args: ConstructorParameters<typeof PlaterSessionHandle>) {
    super(...args);
  }

  /** The sequences the dialog opens on for the plate at 0-based `index` (`Plater::open_platesettings_dialog`). */
  async plateFilamentSequences(index: number): Promise<PlateFilamentSequences> {
    return (await this.request({
      kind: "platerPlateFilamentSequences",
      sessionId: this.sessionId,
      index,
    })) as PlateFilamentSequences;
  }

  /**
   * The dialog's OK on the plate at 0-based `index`: an empty row is Auto and clears the plate's keys of that row.
   * Resolves whether the sequences changed; a change drops that plate's slice result alone, and is not a snapshot.
   */
  async setPlateFilamentSequences(index: number, sequences: PlateFilamentSequences): Promise<boolean> {
    const request = {
      kind: "platerSetPlateFilamentSequences",
      sessionId: this.sessionId,
      index,
      sequences: JSON.stringify(sequences),
    } as const;
    return (await this.request(request)) as boolean;
  }
}
