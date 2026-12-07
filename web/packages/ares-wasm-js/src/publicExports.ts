export * from "./toolpaths.js";
export { ProjectSliceSession, type ProjectSessionSliceResult } from "./projectSliceSession.js";
export { PlaterSession } from "./platerSession.js";
export { PlaterGroupingMethods, type PlateFilamentGrouping } from "./platerGrouping.js";
export {
  PresetCatalog,
  type AmsNoticeCode,
  type AmsSyncMode,
  type AmsSyncRequest,
  type AmsSyncResult,
  type AmsSyncState,
  type AmsTray,
  type AmsTrayMapping,
  type AmsTrayNotice,
  type AmsTrayRef,
  type FilamentSlotState,
} from "./presetCatalog.js";
export type * from "./configDef.js";
export type * from "./types.js";

export type CutDowel = {
  center: [number, number];
  radius: number;
  depthPerSide: number;
  radiusTolerance: number;
  heightTolerance: number;
};

type OneSidedConnectorDimensions = {
  center: [number, number];
  radius: number;
  depth: number;
  radiusTolerance: number;
  heightTolerance: number;
};

export type CutPlug = OneSidedConnectorDimensions & { shape: "circle" | "square"; style: "prism" | "frustum" };
export type CutSnap = OneSidedConnectorDimensions;
export type CutOneSidedConnector = { kind: "plug"; value: CutPlug } | { kind: "snap"; value: CutSnap };
export type CutConnectorEntry = CutOneSidedConnector | { kind: "dowel"; value: CutDowel };
type OrientedDowelDimensions = Omit<CutDowel, "center"> & { center: [number, number, number] };
type OrientedShapedDowel = {
  kind: "dowel";
  value: OrientedDowelDimensions & { shape: "circle" | "hexagon" | "triangle" };
};
export type CutOrientedEntry =
  | {
      kind: "plug";
      value: Omit<OneSidedConnectorDimensions, "center"> & {
        center: [number, number, number];
        shape: "circle";
        style: "prism";
      };
    }
  | { kind: "dowel"; value: OrientedDowelDimensions & { shape?: never } }
  | OrientedShapedDowel
  | { kind: "snap"; value: Omit<CutSnap, "center"> & { center: [number, number, number] } };

type OrientedPlugOrDowel = Exclude<CutOrientedEntry, { kind: "snap" } | OrientedShapedDowel>;
export type CutOrientedConnectorList =
  | readonly [OrientedPlugOrDowel, ...OrientedPlugOrDowel[]]
  | readonly [OrientedShapedDowel]
  | readonly [Extract<CutOrientedEntry, { kind: "snap" }>];
