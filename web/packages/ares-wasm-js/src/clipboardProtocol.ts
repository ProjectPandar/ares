import type { ArrangeSettings, InstanceKey, PlaterLayout } from "./types.js";

/** One selected part: object index, instance index, volume index. */
export type VolumeKey = readonly [number, number, number];

/** Refusal values from the core's delete commands. */
export type DeleteVolumeRefusal =
  "lastSolidPart" | { partOfCut: { connector: boolean; solid: boolean; negative: boolean } };

/** A delete edit's new layout next to its refusals, in core order. */
export interface DeleteVolumeResult {
  layout: PlaterLayout;
  refusals: DeleteVolumeRefusal[];
}

/** Whole-instance clipboard and delete edits. */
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
  | { op: "deleteSelection"; selection: readonly VolumeKey[] }
  | { op: "deleteVolumeRows"; object: number; volumeIds: readonly number[] }
  | { op: "pasteClipboard" };
