import type { ArrangeSettings, LayerHeightProfileEdit, CoordinateType, InstanceKey } from "./types.js";
import type { PlaterEdit } from "./platerEditProtocol.js";
import type { PlaterProjectOptionRequest } from "./purgeMode.js";
import type { NozzleCountRequest } from "./nozzleCount.js";
import type { ExtruderSwitchRequest } from "./extruderSwitch.js";

/** Worker requests answered by a plater session or its printer/project options. */
export type PlaterWorkerRequest =
  | { id: number; kind: "platerCurrentProfiles"; sessionId: number; overrides: string }
  | { id: number; kind: "platerCreate"; sessionId: number; input: Uint8Array; filename: string }
  | {
      id: number;
      kind: "platerCreateWithProfiles";
      sessionId: number;
      input: Uint8Array;
      filename: string;
      catalog: string | number;
      selection: string;
      options: string;
    }
  | { id: number; kind: "platerCreateFromStlFiles"; sessionId: number; inputs: Uint8Array[]; batch: string }
  | {
      id: number;
      kind: "platerCreateFromStlFilesWithProfiles";
      sessionId: number;
      inputs: Uint8Array[];
      batch: string;
      catalog: string | number;
      selection: string;
      options: string;
    }
  | {
      id: number;
      kind: "platerCreateFromStep";
      sessionId: number;
      input: Uint8Array;
      stepImport: string;
    }
  | {
      id: number;
      kind: "platerCreateFromStepWithProfiles";
      sessionId: number;
      input: Uint8Array;
      stepImport: string;
      catalog: string | number;
      selection: string;
      options: string;
    }
  | {
      id: number;
      kind: "platerProfileSettings";
      sessionId: number;
      catalog: string | number;
      selection: string;
      options: string;
    }
  | { id: number; kind: "platerScene"; sessionId: number }
  | { id: number; kind: "platerLayOnFacePlanes"; sessionId: number; object: number; instance: number }
  | { id: number; kind: "platerInvalidValues"; sessionId: number }
  | { id: number; kind: "platerPlateTicks"; sessionId: number; plate: number }
  | {
      id: number;
      kind: "platerEdit";
      sessionId: number;
      edit: PlaterEdit;
      globalOverrides?: Record<string, string | string[]>;
    }
  | {
      id: number;
      kind: "platerLayerHeightProfile";
      sessionId: number;
      object: number;
      edit: LayerHeightProfileEdit;
      settings: { overrides: string } | { catalog: number; selection: string; options: string };
    }
  | { id: number; kind: "platerLayerHeightTexture"; sessionId: number; object: number }
  | { id: number; kind: "platerPaintedFacets"; sessionId: number; object: number; volume: number }
  | { id: number; kind: "platerBoundingSphere"; sessionId: number; object: number; instance: number }
  | { id: number; kind: "platerAbsoluteRotation"; sessionId: number; object: number; instance: number }
  | {
      id: number;
      kind: "platerInstanceFrame";
      sessionId: number;
      object: number;
      instance: number;
      coordinates: CoordinateType;
    }
  | {
      id: number;
      kind: "platerScaleAndSize";
      sessionId: number;
      object: number;
      instance: number;
      coordinates: CoordinateType;
    }
  | { id: number; kind: "platerSetInstalledVendors"; sessionId: number; catalogId: number }
  | { id: number; kind: "platerArrangeSettings"; sessionId: number }
  | { id: number; kind: "platerShownArrangeSettings"; sessionId: number; settings: ArrangeSettings }
  | { id: number; kind: "platerSlice"; sessionId: number; plate: number | undefined; overrides: string }
  | {
      id: number;
      kind: "platerSliceWithProfiles";
      sessionId: number;
      plate: number | undefined;
      catalog: string | number;
      selection: string;
      options: string;
    }
  | {
      id: number;
      kind: "platerSaveProject" | "platerExportGeneric3mf" | "platerExportSliced";
      sessionId: number;
      overrides: string;
      plateIds?: number[];
    }
  | {
      id: number;
      kind: "platerExportStl";
      sessionId: number;
      targetsJson: string | null;
      selectionJson: string | null;
      multiStls: boolean;
    }
  | PlaterProjectOptionRequest
  | NozzleCountRequest
  | ExtruderSwitchRequest
  | {
      id: number;
      kind: "platerSaveProjectWithProfiles" | "platerExportGeneric3mfWithProfiles";
      sessionId: number;
      catalog: string | number;
      selection: string;
      options: string;
    }
  | { id: number; kind: "platerPreview"; sessionId: number; plate: number }
  | { id: number; kind: "platerPlateFilamentGrouping"; sessionId: number; index: number }
  | { id: number; kind: "platerShowsFlushOptions"; sessionId: number; object: number }
  | { id: number; kind: "platerCanDropObjects"; sessionId: number; selection: readonly InstanceKey[] }
  | { id: number; kind: "platerWouldSplitLeaveFloatingParts"; sessionId: number; object: number }
  | { id: number; kind: "platerCanDropParts"; sessionId: number; parts: readonly [number, number, number][] }
  | {
      id: number;
      kind: "platerSetPlateFilamentGrouping";
      sessionId: number;
      index: number;
      mode: string;
      maps: readonly number[] | undefined;
    }
  | { id: number; kind: "platerPlateFilamentSequences"; sessionId: number; index: number }
  | { id: number; kind: "platerSetPlateFilamentSequences"; sessionId: number; index: number; sequences: string }
  | {
      id: number;
      kind: "platerPlateSpiralMode";
      sessionId: number;
      index: number;
      globalOverrides?: Record<string, string | string[]>;
    }
  | {
      id: number;
      kind: "platerSetPlateSpiralMode";
      sessionId: number;
      index: number;
      value: boolean | undefined;
      globalOverrides?: Record<string, string | string[]>;
    }
  | { id: number; kind: "platerTakeSnapshot"; sessionId: number; snapshotId: number }
  | { id: number; kind: "platerLoadSnapshot"; sessionId: number; snapshotId: number }
  | { id: number; kind: "platerDropSnapshots"; sessionId: number; snapshotIds: number[] }
  | {
      id: number;
      kind: "platerMeasureOpen";
      sessionId: number;
      selected: number[];
      useInches: boolean;
      selectionMode: "instance" | "volume";
    }
  | { id: number; kind: "platerMeasureClose" | "platerMeasureState"; sessionId: number }
  | {
      id: number;
      kind: "platerMeasureSetSelection";
      sessionId: number;
      selected: number[];
      selectionMode: "instance" | "volume";
    }
  | { id: number; kind: "platerMeasureSetInches"; sessionId: number; useInches: boolean }
  | {
      id: number;
      kind: "platerMeasurePick" | "platerMeasureHover";
      sessionId: number;
      target: [number, number, number];
      face: number;
      point: [number, number, number];
      pointSelection?: boolean;
    }
  | { id: number; kind: "platerMeasurePickCenter"; sessionId: number; slot: number }
  | { id: number; kind: "platerMeasureReset"; sessionId: number; which: number }
  | { id: number; kind: "platerMeasureEscape"; sessionId: number }
  | { id: number; kind: "platerFree"; sessionId: number };
