/**
 * Toolpath preview data: libvgcode `GCodeInputData` vertices
 * (`src/libvgcode/include/PathVertex.hpp`) as converted by ares-vgcode from
 * `LibVGCodeWrapper.cpp convert(GCodeProcessorResult, ...)`, in the packed
 * layout of ares-wasm `VertexBuffers` (docs/architecture/m853-wasm-moves.md).
 * Vertex `i` owns `values[i * VERTEX_VALUES.length ...]`, `ids[2 * i ...]`
 * and `tags[4 * i ...]`.
 */
export interface Toolpaths {
  vertexCount: number;
  /** Per-vertex floats in `VERTEX_VALUES` order. */
  values: Float32Array<ArrayBuffer>;
  /** Per-vertex `[gcode_id, layer_id]`; `gcode_id` is the 1-based G-code line of the move. */
  ids: Uint32Array<ArrayBuffer>;
  /** Per-vertex `[ExtrusionRoleId, MoveTypeId, extruder_id, color_id]`. */
  tags: Uint8Array<ArrayBuffer>;
  /** Per-vertex libvgcode `move_type_to_option`: an index into `optionTypes`, 255 for none. */
  options: Uint8Array<ArrayBuffer>;
  /** libvgcode `EOptionType` names in index order: bit `i` of `viewRange` `visibleOptions` is `optionTypes[i]`. */
  optionTypes: string[];
  /** Used options, as indices into `optionTypes` in `EOptionType` order (`ViewerImpl.cpp:1013-1015, 1054-1056`). */
  usedOptions: number[];
  /** Moves by `MOVE_TYPES` index, internal split moves excluded (GCodeViewer `m_move_type_counts`). */
  moveTypeCounts: Uint32Array<ArrayBuffer>;
  /** Options shown by default (libvgcode `Settings::options_visibility`) as a `visibleOptions` mask. */
  visibleOptions: number;
  /** libvgcode `ViewerImpl::get_vertex_color` RGBA of each vertex in the `FeatureType` view, at `4 * i`. */
  colors: Uint8Array<ArrayBuffer>;
  /** libvgcode `EViewType` names `viewColors` accepts, in `EViewType` order. */
  viewTypes: string[];
  /** libvgcode `DEFAULT_EXTRUSION_ROLES_COLORS`: RGB of `EXTRUSION_ROLES[i]` at `3 * i`. */
  roleColors: Uint8Array<ArrayBuffer>;
  /** libvgcode `DEFAULT_OPTIONS_COLORS`: RGB of `optionTypes[i]` at `3 * i`. */
  optionColors: Uint8Array<ArrayBuffer>;
  /** libvgcode `Layers::get_zs`: z of each layer. */
  layerZs: Float32Array<ArrayBuffer>;
  /** libvgcode `ViewerImpl::get_layers_estimated_times`: estimated seconds of each layer in the current time mode. */
  layerTimes: Float32Array<ArrayBuffer>;
  spiralVaseMode: boolean;
  /** Engine-selected ColorPrint legend columns and used filament volumes. */
  filamentLegend: FilamentLegend;
  estimation: Estimation;
  /** Legend Custom G-code overview rows of the sliced plate's items, in list order; empty for `sliceWithProfiles`. */
  customGcodeOverview: CustomGCodeOverviewRow[];
  /** libvgcode `ViewerImpl::get_extrusion_roles`: `EXTRUSION_ROLES` ids with extrusions, in id order. */
  extrusionRoles: Uint8Array<ArrayBuffer>;
  /** Normal-mode `get_extrusion_role_estimated_time` of each `extrusionRoles` id, seconds. */
  extrusionRoleTimes: Float32Array<ArrayBuffer>;
  /** libvgcode `extract_pos_and_or_hwa` `[height, width]` of each vertex; empty when packed textures are enabled unless requested. */
  heightsWidths: Float32Array<ArrayBuffer>;
  /** libvgcode `ViewerImpl` segment position of each vertex, stride 3; empty when packed textures are enabled unless requested. */
  segmentPositions: Float32Array<ArrayBuffer>;
  /** libvgcode `extract_pos_and_or_hwa` join angle of each vertex, radians; empty when packed textures are enabled unless requested. */
  segmentAngles: Float32Array<ArrayBuffer>;
  /** Normal-mode `get_travels_estimated_time`, seconds (an f32). */
  travelsTime: number;
  /** Normal-mode `ViewerImpl::get_estimated_time`, seconds (an f32). */
  estimatedTime: number;
  /** Packed in the worker once `AresSlicer.prepareViewerTextures` has run. */
  textures?: ToolpathTextures;
  /** Center-of-mass sums of the plate, object instances, bodies and supports, one record per mass. */
  centerOfMass: CenterOfMass;
}

/** The plate, object instances, bodies and supports' center-of-mass records. */
export interface CenterOfMass {
  /** Number of mass records. */
  count: number;
  /** `[kind (0 plate, 1 object, 2 support, 3 body), assembly, instance, layer count]` per record. */
  headers: Uint32Array<ArrayBuffer>;
  /** Record box min/max xyz followed by belt-box min/max xyz, stride 12. */
  boxes: Float64Array<ArrayBuffer>;
  /** Record box defined, belt-box defined, stride 2. */
  boxFlags: Uint8Array<ArrayBuffer>;
  /** Per layer `[mass, volume, moment xyz, second xyz, cross xyz]`, stride 11, cumulative in layer order. */
  sums: Float64Array<ArrayBuffer>;
  /** Record names: object names for objects, empty for plate, bodies and supports. */
  names: string[];
}

/** Options for `AresSlicer.prepareViewerTextures`. */
export interface ViewerTextureOptions {
  /** Compute E2E FNV-1a probes for drawn segments and recolors (disabled by default for interactive performance). */
  probes?: boolean;
  /** Keep transferring the raw `heightsWidths`, `segmentPositions` and `segmentAngles` arrays alongside packed textures. */
  includeRawArrays?: boolean;
}

/** `w` of the heights/widths/angles texel of travels and wipes: this plus their `EOptionType` index, above the role ids. */
export const KIND_OPTION = 32;

/** libvgcode option markers: every option vertex (`PathVertex::is_option`, `PathVertex.cpp:26-41`) but travels and wipes, which are segments. */
export interface OptionMarkers {
  /** Vertex of each marker, in vertex order. */
  vertices: Uint32Array<ArrayBuffer>;
  /** `[x, y, z]` of each diamond's centre, half a height below its vertex. */
  centers: Float32Array<ArrayBuffer>;
  /** Scaled `[height, width]` of each diamond. */
  sizes: Float32Array<ArrayBuffer>;
  /** RGB of each marker from `Toolpaths.colors`. */
  colors: Uint8Array<ArrayBuffer>;
  /** Layer id of each marker. */
  layers: Float32Array<ArrayBuffer>;
  /** Index into `Toolpaths.optionTypes` of each marker. */
  options: Uint8Array<ArrayBuffer>;
}

/** Per-vertex toolpath textures in the libvgcode `TextureData` layout (`ViewerImpl.cpp:384-541`). */
export interface ToolpathTextures {
  /** libvgcode `width_height` (`ViewerImpl.cpp:352-361`): `[width, height]` texels, rows of up to the maximum texture size. */
  extent: [width: number, height: number];
  /** RGBA32F `[segment position xyz, layer id]` of each vertex. */
  positions: Float32Array<ArrayBuffer>;
  /** RGBA32F `[height, width, angle, kind]` of each vertex: the extrusion role, or `KIND_OPTION` + option index. */
  heightsWidthsAngles: Float32Array<ArrayBuffer>;
  /** Start vertex of each drawn segment: an extrude / travel / wipe vertex's predecessor at another position. */
  segments: Uint32Array<ArrayBuffer>;
  /** `[min xyz, max xyz]` of the extrusion segments other than Custom (GCodeViewer::load paths box); infinite when none. */
  bounds: number[];
  markers: OptionMarkers;
  /** E2E probes of the drawn segments, `count:FNV-1a 32`: end sizes, geometry inputs and `Toolpaths.colors`; present when `probes` is enabled. */
  probes?: { sizes: string; geometry: string; colors: string };
}

/** One item of the legend Custom G-code overview (GCodeViewer.cpp:4517-4544), computed by ares-vgcode. */
export interface CustomGCodeOverviewRow {
  label: "Pause" | "Template" | "Tool Change" | "Custom" | "Unknown";
  /** `find_close_layer_idx + 1`, printed with `%d`. */
  layer: number;
  /** Float sum of the Normal-mode times of the layers before `layer`, seconds. */
  time: number;
}

/** Legend estimation footer inputs (GCodeViewer.cpp:4547-4644). */
export interface Estimation {
  /** `PrintStatistics` after export (Print.hpp:789-816): mm, g and cost. */
  totalUsedFilament: number;
  totalWeight: number;
  totalCost: number;
  /** `modes[Normal]` float `time` and `prepare_time`, seconds. */
  time: number;
  prepareTime: number;
}

export interface RoleUsage {
  /** libvgcode `GCodeExtrusionRole` id. */
  roleId: number;
  meters: number;
  grams: number;
}

/** Core totals and per-move-type stats (`GCodeViewer.cpp:1713-1731,4612-4617,4724-4752,5086-5106`). */
export interface LegendStats {
  roleUsages: RoleUsage[];
  moveTypeTimes: number[];
  moveTypeDistances: number[];
  totalTravelDistance: number;
  totalTravelMoves: number;
  totalFilamentChanges: number;
  totalExtruderChanges: number;
  totalFilamentLoadTime: number;
  totalFilamentUnloadTime: number;
  totalToolChangeTime: number;
  totalSeamGapDistance: number;
  totalSeamScarfDistance: number;
}

export interface FilamentLegend {
  columns: ("Model" | "Support" | "Flushed" | "Tower" | "Total")[];
  rows: { extruderId: number; color: Rgb; volumes: number[] }[];
  /** GCodeProcessorResult metadata, indexed by extruder id; volumes are mm³. */
  filamentDiameters: number[];
  filamentDensities: number[];
  /** Adjusted filament colours, indexed by extruder id. */
  filamentColors: Rgb[];
  /** Dense per-extruder mm³ buckets from GCodeProcessorResult::print_statistics. */
  modelVolumes: number[];
  supportVolumes: number[];
  flushedVolumes: number[];
  towerVolumes: number[];
  stats: LegendStats;
}

/** Per-plate input of the all-plates statistics (`GCodeViewer.cpp:3452-3760`). */
export interface AllPlatesInput {
  modelVolumes: number[];
  supportVolumes: number[];
  flushedVolumes: number[];
  towerVolumes: number[];
  diameters: number[];
  densities: number[];
  colors: Rgb[];
  extruders: number[];
  time: number;
  cost: number;
}

/** Ready-to-display Statistics of All Plates table from the engine. */
export interface AllPlatesStats {
  columns: string[];
  rows: { extruderId: number; color: Rgb; cells: string[] }[];
  totalTime: string;
  totalCost: string;
}

/**
 * `PathVertex` float fields in `Toolpaths.values` order. `actualFeedrate`,
 * `timeStealth`, `layerDuration`, `pressureAdvance`, `acceleration` and
 * `jerk` are 0 until the engine records them.
 */
export const VERTEX_VALUES = [
  "x",
  "y",
  "z",
  "height",
  "width",
  "feedrate",
  "actualFeedrate",
  "mm3PerMm",
  "fanSpeed",
  "temperature",
  "timeNormal",
  "timeStealth",
  "layerDuration",
  "pressureAdvance",
  "acceleration",
  "jerk",
] as const;
export type VertexValue = (typeof VERTEX_VALUES)[number];

/** libvgcode `EMoveType` order (`Types.hpp`). */
export const MOVE_TYPES = [
  "Noop",
  "Retract",
  "Unretract",
  "Seam",
  "ToolChange",
  "ColorChange",
  "PausePrint",
  "CustomGCode",
  "Travel",
  "Wipe",
  "Extrude",
] as const;
export type MoveType = (typeof MOVE_TYPES)[number];
export type MoveTypeId = number;

/** libvgcode `EGCodeExtrusionRole` order (`Types.hpp`), ORCA roles last. */
export const EXTRUSION_ROLES = [
  "None",
  "Perimeter",
  "ExternalPerimeter",
  "OverhangPerimeter",
  "InternalInfill",
  "SolidInfill",
  "TopSolidInfill",
  "Ironing",
  "BridgeInfill",
  "GapFill",
  "Skirt",
  "SupportMaterial",
  "SupportMaterialInterface",
  "WipeTower",
  "Custom",
  "BottomSurface",
  "InternalBridgeInfill",
  "Brim",
  "SupportTransition",
  "Mixed",
] as const;
export type ExtrusionRole = (typeof EXTRUSION_ROLES)[number];
export type ExtrusionRoleId = number;

/** RGB triple. */
export type Rgb = [r: number, g: number, b: number];

/**
 * libvgcode `ColorRange` (`ColorRange.hpp`): the value range of one view type
 * over the shown toolpaths and the palette it maps onto.
 */
export interface ColorRange {
  rangeType: "Linear" | "Logarithmic";
  /** `[min, max]`. */
  range: [min: number, max: number];
  /** `ColorRange::get_values`: the one or two values found, or one value per palette color. */
  values: number[];
  palette: Rgb[];
}

/** Layer dimming and filament translucency settings (`ViewerImpl.cpp:1586-1607`). */
export interface ViewerRenderSettings {
  dimPreviousLayers?: boolean;
  /** `dim_previous_layers_brightness`, 0..1. */
  dimBrightness?: number;
  translucent?: boolean;
}

/** Toolpath colors of one view type and its color range (`null` for views without one, such as `FeatureType`). */
export interface ViewColors {
  /** RGBA of vertex `i` at `4 * i`. */
  colors: Uint8Array<ArrayBuffer>;
  range: ColorRange | null;
  /** E2E probe of `colors` over the drawn segments, as `ToolpathTextures.probes.colors`; with textures only. */
  colorsProbe?: string;
}

/** Vertex indices `[first, last, current]` of the visible view range. */
export type ViewRange = [first: number, last: number, current: number];

/** Moves slider of the shown layers (GCodeViewer `update_moves_slider`): one stop per G-code line. */
export interface MovesSlider {
  /** Stops of the lower and higher thumbs (`IMSlider` `m_lower_value`, `m_higher_value`). */
  thumbs: [lower: number, higher: number];
  /** 1-based G-code line of each stop. */
  gcodeIds: Uint32Array<ArrayBuffer>;
}

/**
 * GCodeViewer tool marker, shown once the view ended before the last move
 * (`GCodeViewer.cpp:1594-1601`): the vertex it is drawn at and the vertex the
 * position window describes (a seam shows the vertex before it outside the
 * FeatureType view, `GCodeViewer.cpp:345-352`).
 */
export interface ToolMarker {
  vertex: number;
  windowVertex: number;
  /** Engine-selected inclusive time and this window vertex's duration, in seconds. */
  time: { elapsedSeconds: number; vertexSeconds: number };
  /** The engine's actual speed profile; kept from an earlier vertex when the engine skipped the update. */
  actualSpeed: ActualSpeedProfile;
}

/**
 * `SequentialView::ActualSpeedImguiWidget` data (`GCodeViewer.hpp:47-59`): the
 * ActualSpeed color range, its levels with RGBA colors in 0..1, and the
 * compressed profile of the current G-code line (`GCodeViewer.cpp:1681-1753`).
 */
export interface ActualSpeedProfile {
  yRange: [number, number];
  levels: { value: number; color: [number, number, number, number] }[];
  /** Distance along the line (mm), actual speed (mm/s), and whether it is a point inside a G-code move. */
  data: { pos: number; speed: number; internal: boolean }[];
}

/** The view between the moves slider thumbs. */
export interface MovesView {
  range: ViewRange;
  /** Stops of the lower and higher thumbs. */
  thumbs: [lower: number, higher: number];
  /** Vertex ids `i` of the enabled segments `i` to `i + 1` (libvgcode `update_enabled_entities`). */
  segments: Uint32Array<ArrayBuffer>;
  /** Vertex ids of the enabled option markers. */
  options: Uint32Array<ArrayBuffer>;
  /** RGBA of vertex `i` at `4 * i`, grayed below the top layer before the last stop. */
  colors: Uint8Array<ArrayBuffer>;
  /** E2E probe of `colors`, as `ViewColors.colorsProbe`. */
  colorsProbe?: string;
  /** The tool marker; `null` while hidden. */
  marker: ToolMarker | null;
  /** `ViewerImpl::has_translucent_toolpaths` (`ViewerImpl.hpp:81`): markers wait for the translucent pass. */
  translucent: boolean;
}

/** One OrcaSlicer option value, including nullable/N/A entries and point lists. */
export type OptionValue = string | number | boolean | null | { value: number; percent: boolean } | OptionValue[];

/** User edits on top of the project config, keyed by option key. */
export type ConfigOverrides = Record<string, OptionValue>;

export interface PathConflict {
  objectNames: [string, string];
  bottomZMm: number;
  /** Viewer layer index at bottom Z (`libvgcode Layers::get_layer_id_at`). */
  layer: number;
  objectIds: [number | null, number | null];
  instanceIds: [number | null, number | null];
}

/** Native warning link target (`Jump to [objectName] (optionKey)`). */
export interface WarningTarget {
  objectId?: number;
  instanceId?: number;
  objectName?: string;
  optionKey?: string;
}

/** Bed/filament `StringObjectException` parameters (`Print.cpp:2848-2870`). */
export interface BedFilamentMismatch {
  plate: number;
  bed: string;
  /** 1-based filament id. */
  filament: number;
  warning: boolean;
}

export interface ValidationErrorInfo {
  message: string;
  target?: WarningTarget;
  bedFilament?: BedFilamentMismatch;
  validation?: boolean;
}

/** Window-only PartPlate pre-slice notices (`PartPlate.cpp:3702-3888`). */
export interface PlateNotices {
  filamentPrintable?: string;
  plaPetgMixed?: string;
  mixtureFilamentIncompatible?: string;
  singleExtruderMixedFilament?: string;
  flushingVolumeZero?: string;
  nozzleFilamentIncompatible?: string;
  mixedFilamentBroken?: string;
  mixedFilamentBrokenUsed?: boolean;
}

/** Window-only placement notices (`GLCanvas3D.cpp:3780-3848`). */
export interface PlacementNotices {
  objectClashed?: string;
  leftExtruder?: string;
  rightExtruder?: string;
  regroup?: boolean;
  plate?: PlateNotices;
}

export interface ValidationOutcome {
  warnings: Extract<SlicingWarning, { kind: "validation" }>[];
  error?: ValidationErrorInfo;
  placement?: PlacementNotices;
}

export type SlicingWarning =
  | { kind: "validation"; message: string; target?: WarningTarget; bedFilament?: BedFilamentMismatch }
  | {
      kind: "slicing";
      level: "non_critical" | "critical";
      messageType:
        | "default"
        | "needSupportOn"
        | "emptyGcodeLayers"
        | "gcodeOverlap"
        | "exclusionVolumeToolpath"
        | "preciseSeamWarning";
      message: string;
      target?: WarningTarget;
    };

/** Structured validation/slicing failure: message plus Native link and retained warnings. */
export interface SliceFailure {
  message: string;
  target?: WarningTarget;
  warnings: SlicingWarning[];
  bedFilament?: BedFilamentMismatch;
  placement?: PlacementNotices;
  validation?: boolean;
}

/** A worker rejection that preserves the slice failure record. */
export class SliceFailureError extends Error {
  readonly warnings: SlicingWarning[];
  readonly target?: WarningTarget;
  readonly bedFilament?: BedFilamentMismatch;
  readonly placement?: PlacementNotices;
  readonly validation: boolean;

  constructor(message: string, failure?: Partial<SliceFailure>) {
    super(message);
    this.name = "SliceFailureError";
    this.warnings = failure?.warnings ?? [];
    this.target = failure?.target;
    this.bedFilament = failure?.bedFilament;
    this.placement = failure?.placement;
    this.validation = failure?.validation ?? false;
  }
}

/** `GCodeProcessorResult::gcode_check_result` (`GCodeProcessor.hpp:176-185`). */
export interface GCodeCheckResult {
  /** Bit 0 multi-extruder area, bit 1 multi-extruder height, bit 2 plate area, bit 3 plate height, bit 11 printed mass. */
  errorCode: number;
  /** extruder id (0-based) -> `[filament id (0-based), object label id]` pairs. */
  printAreaErrorInfos: Record<string, [number, number][]>;
  printHeightErrorInfos: Record<string, [number, number][]>;
  /** `GCodeViewer::is_contained_in_bed` with the ToolpathOutside height guard. */
  toolpathOutside: boolean;
  /** `GLCanvas3D.cpp:12325` ToolHeightOutside. */
  toolHeightOutside: boolean;
  /** First-layer filament ids whose selected bed first-layer temperature is 0. */
  filamentPrintableConflict: number[];
}

export interface SliceResult {
  gcode: Uint8Array<ArrayBuffer>;
  /** The finished `Print::output_filename` (`Print.cpp:5746-5776`). */
  filename: string;
  /** The finished sliced-file name (`Plater.cpp:19666-19749`). */
  slicedFilename: string;
  /** `Processing of the filename_format template failed.` when the finished name failed. */
  filenameError?: string;
  /** Preview data; `null` for `sliceStl`, which the engine does not record moves for yet. */
  toolpaths: Toolpaths | null;
  /** The non-fatal conflict found during path preparation, if any. */
  pathConflict?: PathConflict;
  /** G-code printable-area/height/mass check result (`GCodeProcessorResult::gcode_check_result`). */
  gcodeCheckResult: GCodeCheckResult;
  /** The generated prime tower's real footprint leaves the printable area. */
  primeTowerOutside: boolean;
  /** Core slicing and validation warnings for this plate, in report order. */
  warnings: SlicingWarning[];
}

export function emptyGCodeCheckResult(): GCodeCheckResult {
  return {
    errorCode: 0,
    printAreaErrorInfos: {},
    printHeightErrorInfos: {},
    toolpathOutside: false,
    toolHeightOutside: false,
    filamentPrintableConflict: [],
  };
}

/** `AresSlicer.exportToolpathsObj` result: streamed ZIP names and compressed byte size; empty when nothing is visible. */
export interface ToolpathsObjFile {
  names: readonly string[];
  size: number;
}
