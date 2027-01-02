import type { PlaterLayout, Scene } from "./types.js";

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
  scene: Scene;
}

/** One selected object-list item: object row, instance row or volume row. */
export interface ObjectInfoSelection {
  object: number;
  instance?: number;
  volume?: number;
}

export interface ObjectInfoRepair {
  object: number;
  volume: number | null;
}

export interface ObjectInfoResult {
  text: string;
  warning: boolean;
  nonManifoldEdges: number;
  repair: ObjectInfoRepair | null;
}

export type PlaterFixModelRequest =
  | { id: number; kind: "platerFixModel"; sessionId: number; edit: PlaterFixModelEdit }
  | { id: number; kind: "platerObjectInfo"; sessionId: number; selection: ObjectInfoSelection[]; useInches: boolean };
