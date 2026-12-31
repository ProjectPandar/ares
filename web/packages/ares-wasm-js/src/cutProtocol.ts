import type {
  CutConnectorEntry,
  CutDowel,
  CutGroove,
  CutOrientedConnectorList,
  CutPlug,
  CutSnap,
} from "./publicExports.js";
import type { CutPlacement, CutPlane } from "./types.js";

type CutToParts = {
  keepAsParts: true;
  keepPaint?: boolean;
  groove?: never;
  connectors?: never;
  dowel?: never;
  dowels?: never;
  plug?: never;
  plugs?: never;
  snap?: never;
  snaps?: never;
};
type CutWithConnector = (
  | { dowel: CutDowel; dowels?: never; plug?: never; plugs?: never; snap?: never; snaps?: never }
  | {
      dowels: readonly [CutDowel, CutDowel];
      dowel?: never;
      plug?: never;
      plugs?: never;
      snap?: never;
      snaps?: never;
      keepUpper?: never;
      keepLower?: never;
      placement?: never;
    }
  | { plug: CutPlug; dowel?: never; dowels?: never; plugs?: never; snap?: never; snaps?: never }
  | { plugs: readonly CutPlug[]; dowel?: never; dowels?: never; plug?: never; snap?: never; snaps?: never }
  | { snap: CutSnap; dowel?: never; dowels?: never; plug?: never; plugs?: never; snaps?: never }
  | {
      snaps: readonly [CutSnap, CutSnap];
      snap?: never;
      dowel?: never;
      dowels?: never;
      plug?: never;
      plugs?: never;
      keepUpper?: never;
      keepLower?: never;
      placement?: never;
    }
) & { keepAsParts?: never; connectors?: never; groove?: never; keepPaint?: boolean };
type CutWithConnectorList<List = readonly CutConnectorEntry[]> = {
  connectors: List;
  keepPaint?: boolean;
  groove?: never;
  dowel?: never;
  dowels?: never;
  plug?: never;
  plugs?: never;
  snap?: never;
  snaps?: never;
  keepAsParts?: never;
  keepUpper?: never;
  keepLower?: never;
  placement?: never;
};
type CutResult =
  | CutToParts
  | CutWithConnector
  | {
      groove?: never;
      keepUpper: boolean;
      keepLower: boolean;
      placement?: CutPlacement;
      keepPaint?: boolean;
      dowels?: never;
      snaps?: never;
      connectors?: never;
    };

type CutWithGroove = {
  groove: CutGroove;
  keepUpper?: boolean;
  keepLower?: boolean;
  placement?: CutPlacement;
  keepPaint?: boolean;
  connectors?: never;
  dowel?: never;
  dowels?: never;
  plug?: never;
  plugs?: never;
  snap?: never;
  snaps?: never;
  keepAsParts?: never;
};

type CutWithStoredConnectors = {
  storedConnectors: true;
  placement?: CutPlacement;
  keepPaint?: boolean;
  groove?: never;
  connectors?: never;
  dowel?: never;
  dowels?: never;
  plug?: never;
  plugs?: never;
  snap?: never;
  snaps?: never;
  keepAsParts?: never;
  keepUpper?: never;
  keepLower?: never;
};
type CutWithOrientedConnector = CutWithConnectorList<CutOrientedConnectorList>;
export type CutEdit = { op: "cut"; object: number; instance: number } & (
  | { plane: CutPlane; result: CutResult }
  | { plane: number; result: CutWithConnectorList }
  | { plane: Exclude<CutPlane, number>; result: CutWithOrientedConnector | CutWithGroove | CutWithStoredConnectors }
);

export type CutArgs =
  | [
      object: number,
      instance: number,
      plane: CutPlane,
      keepUpper: boolean,
      keepLower: boolean,
      placement?: CutPlacement,
      keepPaint?: boolean,
    ]
  | [object: number, instance: number, plane: CutPlane, result: CutToParts]
  | [
      object: number,
      instance: number,
      plane: Exclude<CutPlane, number>,
      result: CutWithOrientedConnector | CutWithGroove | CutWithStoredConnectors,
    ]
  | [object: number, instance: number, z: number, result: CutWithConnector | CutWithConnectorList];
