import type { ArrangeSettings, InstanceKey, LayerRange, SettingsRow, VolumeKey } from "./types.js";

/** Settings as a request names them: overrides of the loaded project, or presets of a catalog. */
export type SettingsPayload = { overrides: string } | { catalog: number; selection: string; options: string };

/** Clipboard and delete edits of whole instances and of parts. */
export type ClipboardEdit =
  | {
      op: "cloneObjects";
      selection: readonly InstanceKey[];
      count: number;
      arrange: boolean;
      settings: ArrangeSettings;
    }
  | { op: "copySelection"; selection: readonly InstanceKey[] }
  | { op: "cutSelection"; selection: readonly InstanceKey[] }
  | { op: "deleteSelection"; selection: readonly InstanceKey[] }
  | { op: "pasteClipboard" }
  | { op: "copyParts"; selection: readonly VolumeKey[] }
  | { op: "cutParts"; selection: readonly VolumeKey[] }
  | { op: "deleteVolumes"; selection: readonly VolumeKey[] }
  | { op: "removeParts"; selection: readonly VolumeKey[] }
  | { op: "pasteParts"; object: number; instance: number }
  | { op: "invalidateCutInfo" | "deleteAllConnectors"; object: number }
  | { op: "copySettings"; object: number; volume?: number }
  | { op: "pasteSettings"; rows: readonly SettingsRow[]; settings: SettingsPayload }
  | { op: "copyLayerRanges"; object: number; ranges?: readonly LayerRange[] }
  | { op: "pasteLayerRanges"; object: number };

/** A solid or negative volume of a cut object is not deleted: `object` and `volume` index the scene. */
export class CutPartError extends Error {
  constructor(
    readonly object: number,
    readonly volume: number,
  ) {
    super("The part belongs to a cut object");
  }
}
