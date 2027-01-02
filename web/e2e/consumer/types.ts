// Every public type must resolve from the package root under both bundler and
// nodenext resolution; each assertion fails to compile if a type drifts.
import {
  AresSlicer,
  type AresSlicerOptions,
  type ConfigOptionDef,
  type ConfigOptionMode,
  type CompatiblePresets,
  type MissingParent,
  type SelectablePrinter,
  type PrinterModel,
  type CurrentPrinter,
  PresetCatalog,
  type CenterOfMass,
  type ColorRange,
  type ConfigOverrides,
  type CoordinateType,
  type SlicingStatus,
  type GCodeCheckResult,
  type Rgb,
  type ViewColors,
  type ViewerRenderSettings,
  type ConfigValue,
  type CustomGCodeOverviewRow,
  EXTRUSION_ROLES,
  type ExtrusionRole,
  type ExtrusionRoleId,
  type Matrix4,
  MOVE_TYPES,
  type MoveType,
  type MoveTypeId,
  type MovesSlider,
  type MovesView,
  type ToolMarker,
  type ActualSpeedProfile,
  type OptionMap,
  type OptionValue,
  type ParsedPresetBundle,
  PlaterSession,
  type PlaterLayout,
  type PrintConfigDef,
  type ProfileSelection,
  type ProfileSliceOptions,
  type ProjectSettings,
  type Scene,
  type DirectProjectSliceOptions,
  type CutOrientedEntry,
  type SceneInstance,
  type SceneObject,
  type ScenePlate,
  type SceneVolume,
  type SliceResult,
  type SlicingWarning,
  type Toolpaths,
  VERTEX_VALUES,
  type ViewRange,
  type VertexValue,
  type VolumeType,
} from "@ares-slicer/wasm";

type Equal<A, B> = (<T>() => T extends A ? 1 : 2) extends <T>() => T extends B ? 1 : 2 ? true : false;
const assert = <T extends true>(): T => true as T;

export const checks = [
  assert<Equal<ReturnType<AresSlicer["loadScene"]>, Promise<Scene>>>(),
  assert<Equal<ReturnType<AresSlicer["printConfigDef"]>, Promise<PrintConfigDef>>>(),
  assert<Equal<PrintConfigDef["options"], ConfigOptionDef[]>>(),
  assert<Equal<ConfigOptionDef["mode"], ConfigOptionMode>>(),
  assert<
    Equal<
      Parameters<AresSlicer["sliceProject"]>,
      [Uint8Array, number?, Record<string, string | string[]>?, DirectProjectSliceOptions?]
    >
  >(),
  assert<Equal<ReturnType<AresSlicer["sliceProject"]>, Promise<SliceResult>>>(),
  assert<Equal<Toolpaths["centerOfMass"], CenterOfMass>>(),
  assert<
    Equal<
      Parameters<AresSlicer["sliceWithProfiles"]>,
      [Uint8Array, string, string, ProfileSelection, ProfileSliceOptions]
    >
  >(),
  assert<Equal<ReturnType<AresSlicer["sliceWithProfiles"]>, Promise<SliceResult>>>(),
  assert<
    Equal<Parameters<AresSlicer["placementScene"]>, [Uint8Array, string, string, ProfileSelection, ProfileSliceOptions]>
  >(),
  assert<Equal<ReturnType<AresSlicer["placementScene"]>, Promise<Scene>>>(),
  assert<
    Equal<
      Parameters<AresSlicer["profileSettings"]>,
      [Uint8Array, string, string, ProfileSelection, ProfileSliceOptions]
    >
  >(),
  assert<Equal<ReturnType<AresSlicer["profileSettings"]>, Promise<OptionMap>>>(),
  assert<Equal<ProfileSelection, { machine: string; process: string; filaments: string[] }>>(),
  assert<
    Equal<
      ProfileSliceOptions,
      {
        allow_mix_temp?: boolean;
        plate?: number;
        seed: number;
        render_thumbnails?: boolean;
        overrides?: Record<string, string | string[]>;
        preset_edits?: {
          kind: "filament" | "process" | "machine";
          name: string;
          overrides: Record<string, string | string[]>;
        }[];
        placement?: "none" | "center";
        signal?: AbortSignal;
      }
    >
  >(),
  assert<Equal<ReturnType<AresSlicer["sliceStl"]>, Promise<SliceResult>>>(),
  assert<Equal<Parameters<AresSlicer["createPlaterSession"]>, [Uint8Array, string]>>(),
  assert<Equal<ReturnType<AresSlicer["createPlaterSession"]>, Promise<PlaterSession>>>(),
  assert<Equal<Parameters<PlaterSession["translate"]>, [number, number, [number, number, number], CoordinateType?]>>(),
  assert<Equal<ReturnType<PlaterSession["translate"]>, Promise<PlaterLayout>>>(),
  assert<Equal<ReturnType<PlaterSession["scene"]>, Promise<Scene>>>(),
  assert<
    Equal<
      Parameters<PlaterSession["slice"]>,
      [
        number?,
        Record<string, string | string[]>?,
        ((status: SlicingStatus) => void)?,
        { allowMixTemp?: boolean; signal?: AbortSignal }?,
      ]
    >
  >(),
  assert<Equal<SlicingStatus, { percent: number; text: string }>>(),
  assert<Equal<ReturnType<PlaterSession["slice"]>, Promise<SliceResult>>>(),
  assert<Equal<ScenePlate["origin"], [number, number] | undefined>>(),
  assert<Equal<Parameters<AresSlicer["parsePresetBundle"]>, [Uint8Array, string]>>(),
  assert<Equal<ReturnType<AresSlicer["parsePresetBundle"]>, Promise<ParsedPresetBundle>>>(),
  assert<Equal<Parameters<AresSlicer["filterCompatiblePresets"]>, [string, string, string?]>>(),
  assert<Equal<ReturnType<AresSlicer["filterCompatiblePresets"]>, Promise<CompatiblePresets>>>(),
  assert<
    Equal<Parameters<AresSlicer["decodeConfigValues"]>, [readonly (readonly [key: string, serialized: string])[]]>
  >(),
  assert<Equal<ReturnType<AresSlicer["decodeConfigValues"]>, Promise<ConfigValue[]>>>(),
  assert<
    Equal<Parameters<AresSlicer["encodeConfigValues"]>, [readonly (readonly [key: string, value: ConfigValue])[]]>
  >(),
  assert<Equal<ReturnType<AresSlicer["encodeConfigValues"]>, Promise<string[]>>>(),
  assert<Equal<CompatiblePresets["diagnostics"][number]["kind"], "machine" | "process" | "filament">>(),
  assert<Equal<CompatiblePresets["missing_parents"], MissingParent[]>>(),
  assert<Equal<MissingParent, { kind: "machine" | "process" | "filament"; name: string; parent: string }>>(),
  assert<Equal<ReturnType<AresSlicer["createPresetCatalog"]>, Promise<PresetCatalog>>>(),
  assert<Equal<Parameters<PresetCatalog["addVendor"]>, [Uint8Array]>>(),
  assert<Equal<Parameters<PresetCatalog["addImport"]>, [Uint8Array, string]>>(),
  assert<Equal<Parameters<PresetCatalog["filterCompatible"]>, [string, string?]>>(),
  assert<Equal<ReturnType<PresetCatalog["filterCompatible"]>, Promise<CompatiblePresets>>>(),
  assert<Equal<ReturnType<PresetCatalog["printers"]>, Promise<SelectablePrinter[]>>>(),
  assert<Equal<ReturnType<PresetCatalog["printerModels"]>, Promise<PrinterModel[]>>>(),
  assert<Equal<PrinterModel, { model: string }>>(),
  assert<Equal<Parameters<PresetCatalog["similarPrinterPreset"]>, [string, string, CurrentPrinter]>>(),
  assert<Equal<CurrentPrinter, { name: string; printer_variant: string }>>(),
  assert<Equal<ReturnType<PresetCatalog["similarPrinterPreset"]>, Promise<string | null>>>(),
  assert<Equal<SelectablePrinter, { vendor: string; name: string; printer_model: string; printer_variant: string }>>(),
  assert<Equal<ReturnType<PresetCatalog["free"]>, Promise<void>>>(),
  assert<Equal<ReturnType<AresSlicer["ready"]>, Promise<void>>>(),
  assert<
    Equal<
      AresSlicerOptions,
      {
        worker: Worker;
        wasmUrl: string | URL;
        stepWasmUrl?: string | URL;
        jsRunnerUrl?: string | URL;
        onCrash?: (message: string) => void;
        createWorker?: () => Worker;
        helperWasmUrl?: string | URL;
      }
    >
  >(),
  assert<
    Equal<
      SliceResult,
      {
        gcode: Uint8Array<ArrayBuffer>;
        filename: string;
        slicedFilename: string;
        filenameError?: string;
        toolpaths: Toolpaths | null;
        pathConflict?: {
          objectNames: [string, string];
          bottomZMm: number;
          layer: number;
          objectIds: [number | null, number | null];
          instanceIds: [number | null, number | null];
        };
        gcodeCheckResult: GCodeCheckResult;
        primeTowerOutside: boolean;
        warnings: SlicingWarning[];
      }
    >
  >(),
  assert<Equal<Scene["format"], "3mf" | "stl" | "step" | "obj" | "glb" | "amf" | "drc">>(),
  assert<Equal<Scene["positions"], Float32Array<ArrayBuffer>>>(),
  assert<Equal<Scene["indices"], Uint32Array<ArrayBuffer>>>(),
  assert<Equal<Scene["settings"], ProjectSettings | null>>(),
  assert<Equal<Scene["objects"], SceneObject[]>>(),
  assert<Equal<Scene["plates"], ScenePlate[]>>(),
  assert<Equal<SceneObject["volumes"], SceneVolume[]>>(),
  assert<Equal<SceneObject["instances"], SceneInstance[]>>(),
  assert<Equal<SceneVolume["type"], VolumeType>>(),
  assert<Equal<SceneVolume["matrix"], Matrix4>>(),
  assert<Equal<SceneInstance["id"], [number, number, number]>>(),
  assert<Equal<ProjectSettings["printer"], OptionMap>>(),
  assert<Equal<ConfigOverrides[string], OptionValue>>(),
  assert<Equal<Toolpaths["values"], Float32Array<ArrayBuffer>>>(),
  assert<Equal<Toolpaths["ids"], Uint32Array<ArrayBuffer>>>(),
  assert<Equal<Toolpaths["tags"], Uint8Array<ArrayBuffer>>>(),
  assert<Equal<Toolpaths["layerZs"], Float32Array<ArrayBuffer>>>(),
  assert<Equal<VertexValue, (typeof VERTEX_VALUES)[number]>>(),
  assert<Equal<Toolpaths["options"], Uint8Array<ArrayBuffer>>>(),
  assert<Equal<Toolpaths["optionTypes"], string[]>>(),
  assert<Equal<Toolpaths["visibleOptions"], number>>(),
  assert<Equal<Toolpaths["moveTypeCounts"], Uint32Array<ArrayBuffer>>>(),
  assert<Equal<Toolpaths["colors"], Uint8Array<ArrayBuffer>>>(),
  assert<Equal<Toolpaths["viewTypes"], string[]>>(),
  assert<Equal<Toolpaths["roleColors"], Uint8Array<ArrayBuffer>>>(),
  assert<Equal<Toolpaths["optionColors"], Uint8Array<ArrayBuffer>>>(),
  assert<Equal<Toolpaths["customGcodeOverview"], CustomGCodeOverviewRow[]>>(),
  assert<
    Equal<
      CustomGCodeOverviewRow,
      { label: "Pause" | "Template" | "Tool Change" | "Custom" | "Unknown"; layer: number; time: number }
    >
  >(),
  assert<Equal<Parameters<AresSlicer["viewColors"]>, [string, number, number, ViewerRenderSettings?]>>(),
  assert<Equal<ReturnType<AresSlicer["viewColors"]>, Promise<ViewColors>>>(),
  assert<Equal<ViewColors["colors"], Uint8Array<ArrayBuffer>>>(),
  assert<Equal<ViewColors["range"], ColorRange | null>>(),
  assert<Equal<ColorRange["rangeType"], "Linear" | "Logarithmic">>(),
  assert<Equal<ColorRange["range"], [min: number, max: number]>>(),
  assert<Equal<ColorRange["values"], number[]>>(),
  assert<Equal<ColorRange["palette"], Rgb[]>>(),
  assert<Equal<Rgb, [r: number, g: number, b: number]>>(),
  assert<Equal<Parameters<AresSlicer["viewRange"]>, [[number, number], number, number]>>(),
  assert<Equal<ReturnType<AresSlicer["viewRange"]>, Promise<ViewRange>>>(),
  assert<Equal<Parameters<AresSlicer["movesSlider"]>, [[number, number], number, number, (number | undefined)?]>>(),
  assert<Equal<ReturnType<AresSlicer["movesSlider"]>, Promise<MovesSlider>>>(),
  assert<Equal<MovesSlider["thumbs"], [lower: number, higher: number]>>(),
  assert<Equal<MovesView["thumbs"], [lower: number, higher: number]>>(),
  assert<Equal<MovesSlider["gcodeIds"], Uint32Array<ArrayBuffer>>>(),
  assert<Equal<Parameters<AresSlicer["movesHigher"]>, [number, string, number, number, ViewerRenderSettings?]>>(),
  assert<Equal<ReturnType<AresSlicer["movesHigher"]>, Promise<MovesView>>>(),
  assert<Equal<MovesView["range"], ViewRange>>(),
  assert<Equal<MovesView["segments"] | MovesView["options"], Uint32Array<ArrayBuffer>>>(),
  assert<Equal<MovesView["colors"], Uint8Array<ArrayBuffer>>>(),
  assert<Equal<MovesView["marker"], ToolMarker | null>>(),
  assert<
    Equal<
      ToolMarker,
      {
        vertex: number;
        windowVertex: number;
        time: { elapsedSeconds: number; vertexSeconds: number };
        actualSpeed: ActualSpeedProfile;
      }
    >
  >(),
  assert<
    Equal<
      ActualSpeedProfile,
      {
        yRange: [number, number];
        levels: { value: number; color: [number, number, number, number] }[];
        data: { pos: number; speed: number; internal: boolean }[];
      }
    >
  >(),
  assert<Equal<MoveType, (typeof MOVE_TYPES)[number]>>(),
  assert<Equal<ExtrusionRole, (typeof EXTRUSION_ROLES)[number]>>(),
  assert<Equal<MoveTypeId | ExtrusionRoleId, number>>(),
];

const angle = (12 * Math.PI) / 180;
const [sin, cos] = [Math.sin(angle), Math.cos(angle)];
const frame = {
  center: [135.5, 136, 5] as const,
  rotation: [cos, 0, -sin, 0, 1, 0, sin, 0, cos] as const,
};
const plug = { style: "prism" as const, radius: 1.5, depth: 1.5, radiusTolerance: 0.25, heightTolerance: 0.5 };
const firstCenter: [number, number, number] = [136.75, 133, 5 - 1.25 * Math.tan(angle)];
const triangle = {
  kind: "plug" as const,
  value: {
    ...plug,
    shape: "triangle" as const,
    center: [136.75, 139, firstCenter[2]] satisfies [number, number, number],
  },
};

export function cutWithSquareAndTrianglePlugs(session: PlaterSession) {
  return session.cut(0, 0, frame, {
    connectors: [{ kind: "plug", value: { ...plug, center: firstCenter, shape: "square" } }, triangle],
  });
}

export function cutWithHexagonAndTrianglePlugs(session: PlaterSession) {
  return session.cut(0, 0, frame, {
    connectors: [{ kind: "plug", value: { ...plug, center: firstCenter, shape: "hexagon" } }, triangle],
  });
}

const frustumPlug: Extract<CutOrientedEntry, { kind: "plug" }> = {
  kind: "plug",
  value: {
    ...plug,
    center: [136.75, 135, 5 - 1.25 * Math.tan(angle)],
    shape: "square",
    style: "frustum",
  },
};

export function cutWithFrustumPlug(session: PlaterSession) {
  return session.cut(0, 0, frame, { connectors: [frustumPlug] });
}
