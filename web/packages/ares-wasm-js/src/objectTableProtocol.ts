import type { ObjectTableRowRef, ObjectTableSort } from "./objectTable.js";

export type ObjectTableWorkerRequest =
  | { id: number; kind: "platerObjectTable"; sessionId: number; sort?: ObjectTableSort }
  | {
      id: number;
      kind: "platerObjectTableSidePanel";
      sessionId: number;
      row: ObjectTableRowRef;
      category: string;
    }
  | { id: number; kind: "platerObjectTableEdit"; sessionId: number; request: string }
  | { id: number; kind: "platerObjectTablePastePlan"; sessionId: number; request: string };
