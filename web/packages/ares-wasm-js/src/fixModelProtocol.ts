import type { PlaterLayout } from "./types.js";

/** One `ObjectList::fix_through_cgal` / `fix_all_through_cgal` invocation. */
export type PlaterFixModelEdit =
  | { mode: "objects"; objects: readonly number[]; keepPainting: boolean }
  | { mode: "volumes"; object: number; volumes: readonly number[]; keepPainting: boolean }
  | { mode: "all"; allPlates: boolean; keepPainting: boolean };

/** Exact messages and lists built by `GUI_ObjectList.cpp:6527-6589`. */
export interface FixModelOutcome {
  repaired: string[];
  failed: { model: string; reason: string }[];
  unchanged: number;
  paintingRemoved: boolean;
  modifiedObjects: number[];
  message: string;
  paintingNotice: string | null;
}

/** The edit's outcome and the plater layout; the caller refreshes the scene for changed meshes. */
export interface FixModelResult {
  outcome: FixModelOutcome;
  layout: PlaterLayout;
}

/** `Plater::show_object_info` selection (`Plater.cpp:23757-23852`). */
export type ObjectInfoSelection =
  | { kind: "closed" }
  | { kind: "object"; object: number }
  | { kind: "instance"; object: number; instance: number }
  | { kind: "part"; object: number; instance: number; volume: number }
  | { kind: "multipleObjects"; count: number }
  | { kind: "multipleParts"; count: number };

export interface ObjectInfoResult {
  text: string;
  warning: boolean;
  nonManifoldEdges: number;
}

export type PlaterFixModelRequest =
  | { id: number; kind: "platerFixModel"; sessionId: number; edit: PlaterFixModelEdit }
  | { id: number; kind: "platerObjectInfo"; sessionId: number; selection: ObjectInfoSelection };
