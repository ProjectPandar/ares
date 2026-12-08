import type { FlushingVolumesRoute } from "./types.js";

export type PurgeMode = "Default" | "Saving" | "Fast";
export type FastPurgeMode = Exclude<PurgeMode, "Saving">;

/** Sidebar visibility and the project mode after loading a printer (Tab.cpp:6491–6510). */
export type PurgeModeState = { show: boolean; mode: PurgeMode; supportsFast: boolean };

export type PurgeModeOperation =
  | { op: "read" }
  | { op: "set"; mode: FastPurgeMode }
  | { op: "sync"; printer?: string }
  | { op: "inherit"; previous: number };

export type PlaterProjectOptionRequest =
  | { id: number; kind: "platerFlushingVolumes"; sessionId: number; route: FlushingVolumesRoute }
  | { id: number; kind: "platerPurgeMode"; sessionId: number; operation: PurgeModeOperation }
  | { id: number; kind: "printerPurgeMode"; printer: string };
