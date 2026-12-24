import type { ArrangeSettings, InstanceKey } from "./types.js";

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
  | { op: "deleteSelection"; selection: readonly InstanceKey[] }
  | { op: "pasteClipboard" };
