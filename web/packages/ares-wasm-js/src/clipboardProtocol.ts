import type { ArrangeSettings, InstanceKey, VolumeKey } from "./types.js";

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
  | { op: "invalidateCutInfo" | "deleteAllConnectors"; object: number };

/** A solid or negative volume of a cut object is not deleted: `object` and `volume` index the scene. */
export class CutPartError extends Error {
  constructor(
    readonly object: number,
    readonly volume: number,
  ) {
    super("The part belongs to a cut object");
  }
}
