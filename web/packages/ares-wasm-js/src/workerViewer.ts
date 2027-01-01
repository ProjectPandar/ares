import {
  optionColors,
  optionTypes,
  roleColors,
  type SliceOutput,
  type VertexBuffers,
  viewTypes,
} from "./wasm/ares_wasm.js";
import type { WorkerRequest } from "./protocol.js";
import {
  type ActualSpeedProfile,
  type CenterOfMass,
  type ColorRange,
  emptyGCodeCheckResult,
  type GCodeCheckResult,
  type MovesSlider,
  type MovesView,
  type PathConflict,
  type SliceResult,
  type SlicingWarning,
  type Toolpaths,
  type ViewColors,
  type ViewRange,
} from "./toolpaths.js";
import { colorsProbe, packTextures, prepareViewerTextures, rawSegmentArraysRequested } from "./toolpathTextures.js";
import { readColors, readEnabled, readRanges, readVertexArrays } from "./workerTransfer.js";

// wasm-bindgen returns `Vec<u8>` as a `.slice()` copy out of wasm memory: always a fresh, transferable ArrayBuffer.
export const owned = (bytes: Uint8Array) => bytes as Uint8Array<ArrayBuffer>;

/** Vertices of the latest `sliceProject`, loaded in libvgcode `ViewerImpl` for `viewRange` and `viewColors`. */
let viewer: VertexBuffers | undefined;
/** The latest sliced vertices of each plater session plate (`PartPlate::m_gcode_result`), by `sessionId:plate`. */
const plateViewers = new Map<string, VertexBuffers>();
/** Incremented whenever the active viewer, texture probe flag, or layer range changes, scoping `movesHigher` color reuse. */
let viewerColorEpoch = 0;
let sentColorsEpoch = -1;
const sentMovesColors = new Set<string>();

export function replaceViewer(next?: VertexBuffers) {
  viewerColorEpoch++;
  if (viewer && ![...plateViewers.values()].includes(viewer)) viewer.free();
  viewer = next;
}

/** Keeps the active vertices as plate `plate`'s result, replacing its previous one. */
export function keepPlateViewer(sessionId: number, plate: number | undefined) {
  const key = `${sessionId}:${plate ?? 1}`;
  const previous = plateViewers.get(key);
  plateViewers.set(key, viewer!);
  if (previous !== viewer) previous?.free();
}

/**
 * A plate's grouping change invalidates its own slice result alone
 * (`Plater.cpp:23322-23327`). With `keepOnScreen` the plate keeps its vertices
 * on screen, as it keeps its G-code result until it is sliced again, which is
 * what a tick change does (`PartPlate::update_slice_result_valid_state`,
 * Plater.cpp:8205-8210); `replaceViewer` frees them with the next result.
 */
export function dropPlateViewer(sessionId: number, plate: number, keepOnScreen = false) {
  const key = `${sessionId}:${plate}`;
  const plateViewer = plateViewers.get(key);
  if (!plateViewer) return;
  plateViewers.delete(key);
  if (plateViewer === viewer) {
    if (keepOnScreen) return;
    viewer = undefined;
  }
  plateViewer.free();
}

/** An edit or release invalidates every slice result of the session. */
export function dropPlateViewers(sessionId: number) {
  for (const [key, plateViewer] of plateViewers) {
    if (!key.startsWith(`${sessionId}:`)) continue;
    plateViewers.delete(key);
    if (plateViewer === viewer) viewer = undefined;
    plateViewer.free();
  }
}

export function activatePlateViewer(sessionId: number, plate: number): boolean {
  const plateViewer = plateViewers.get(`${sessionId}:${plate}`);
  if (plateViewer) replaceViewer(plateViewer);
  return plateViewer !== undefined;
}

const ZERO_FILAMENT_CHANGE_STATS: SliceResult["filamentChangeStats"] = {
  single: { filament_flush_weight: 0, flush_filament_change_count: 0, filament_change_count: 0 },
  best: { filament_flush_weight: 0, flush_filament_change_count: 0, filament_change_count: 0 },
  curr: { filament_flush_weight: 0, flush_filament_change_count: 0, filament_change_count: 0 },
};

/** A plain STL slice records no moves, so it has neither preview data nor a printable-area check. */
export function stlResult(gcode: Uint8Array<ArrayBuffer>): [SliceResult, Transferable[]] {
  const gcodeCheckResult = emptyGCodeCheckResult();
  return [
    {
      gcode,
      toolpaths: null,
      gcodeCheckResult,
      primeTowerOutside: false,
      warnings: [],
      filamentMap: [],
      filamentChangeStats: ZERO_FILAMENT_CHANGE_STATS,
      settingsIds: { printer: "", print: "", filament: [] },
      bedType: "",
      beltTiltAngle: 0,
      onlyGcode: false,
    },
    [gcode.buffer],
  ];
}

export function processedResult(output: SliceOutput): [SliceResult, Transferable[]] {
  let vertices: VertexBuffers | undefined;
  let retained = false;
  try {
    let gcode: Uint8Array<ArrayBuffer>;
    let estimation: Toolpaths["estimation"];
    let conflictJson: string | undefined;
    let primeTowerOutside: boolean;
    let checkJson: string;
    let warnings: SlicingWarning[];
    let customGcodeOverview: Toolpaths["customGcodeOverview"];
    let filamentMap: number[];
    let filamentChangeStats: SliceResult["filamentChangeStats"];
    let settingsIds: SliceResult["settingsIds"];
    let bedType: string;
    let beltTiltAngle: number;
    let onlyGcode: boolean;
    try {
      filamentMap = Array.from(output.filamentMap);
      filamentChangeStats = JSON.parse(output.filamentChangeStats) as SliceResult["filamentChangeStats"];
      settingsIds = JSON.parse(output.settingsIds) as SliceResult["settingsIds"];
      bedType = output.bedType;
      beltTiltAngle = output.beltTiltAngle;
      onlyGcode = output.onlyGcode;
      gcode = owned(output.takeGcode());
      vertices = output.takeVertices();
      estimation = JSON.parse(output.estimation);
      conflictJson = output.pathConflict;
      primeTowerOutside = output.primeTowerOutside;
      checkJson = output.gcodeCheckResult;
      warnings = JSON.parse(output.warnings) as SlicingWarning[];
      customGcodeOverview = JSON.parse(output.customGcodeOverview());
    } finally {
      output.free();
    }
    const pathConflict = conflictJson === undefined ? undefined : (JSON.parse(conflictJson) as PathConflict);
    const gcodeCheckResult = JSON.parse(checkJson) as GCodeCheckResult;
    const arrays = readVertexArrays(vertices, rawSegmentArraysRequested());
    const center = vertices.takeCenterOfMass();
    const centerOfMass: CenterOfMass = {
      count: center.count,
      headers: center.takeHeaders() as Uint32Array<ArrayBuffer>,
      boxes: center.takeBoxes() as Float64Array<ArrayBuffer>,
      boxFlags: center.takeBoxFlags() as Uint8Array<ArrayBuffer>,
      sums: center.takeSums() as Float64Array<ArrayBuffer>,
      names: center.takeNames(),
    };
    center.free();
    const toolpaths: Toolpaths = {
      vertexCount: vertices.count,
      values: arrays.values,
      ids: arrays.ids,
      tags: arrays.tags,
      options: arrays.options,
      optionTypes: optionTypes(),
      moveTypeCounts: vertices.takeMoveTypeCounts() as Uint32Array<ArrayBuffer>,
      visibleOptions: vertices.visibleOptions,
      colors: arrays.colors,
      viewTypes: viewTypes(),
      roleColors: owned(roleColors()),
      optionColors: owned(optionColors()),
      layerZs: vertices.takeLayerZs() as Float32Array<ArrayBuffer>,
      layerTimes: vertices.takeLayerTimes() as Float32Array<ArrayBuffer>,
      spiralVaseMode: vertices.spiralVaseMode,
      filamentLegend: JSON.parse(vertices.filamentLegend()),
      estimation,
      customGcodeOverview,
      extrusionRoles: owned(vertices.extrusionRoles()),
      extrusionRoleTimes: vertices.extrusionRoleTimes() as Float32Array<ArrayBuffer>,
      heightsWidths: arrays.heightsWidths,
      segmentPositions: arrays.segmentPositions,
      segmentAngles: arrays.segmentAngles,
      travelsTime: vertices.travelsTime,
      estimatedTime: vertices.estimatedTime,
      textures: packTextures(vertices, arrays),
      centerOfMass,
    };
    const {
      values,
      ids,
      tags,
      options,
      moveTypeCounts,
      colors,
      roleColors: roles,
      optionColors: optionRgb,
      layerZs,
      layerTimes,
      extrusionRoles,
      extrusionRoleTimes,
      heightsWidths,
      segmentPositions,
      segmentAngles,
      textures,
      centerOfMass: centerArrays,
    } = toolpaths;
    const rawTransfers = heightsWidths.byteLength
      ? [heightsWidths.buffer, segmentPositions.buffer, segmentAngles.buffer]
      : [];
    const result: [SliceResult, Transferable[]] = [
      {
        gcode,
        toolpaths,
        pathConflict,
        gcodeCheckResult,
        primeTowerOutside,
        warnings,
        filamentMap: filamentMap!,
        filamentChangeStats: filamentChangeStats!,
        settingsIds: settingsIds!,
        bedType: bedType!,
        beltTiltAngle: beltTiltAngle!,
        onlyGcode: onlyGcode!,
      },
      [
        gcode.buffer,
        values.buffer,
        ids.buffer,
        tags.buffer,
        options.buffer,
        moveTypeCounts.buffer,
        colors.buffer,
        roles.buffer,
        optionRgb.buffer,
        layerZs.buffer,
        layerTimes.buffer,
        extrusionRoles.buffer,
        extrusionRoleTimes.buffer,
        centerArrays.headers.buffer,
        centerArrays.boxes.buffer,
        centerArrays.boxFlags.buffer,
        centerArrays.sums.buffer,
        ...rawTransfers,
        ...(textures ? [textures.positions.buffer, textures.heightsWidthsAngles.buffer, textures.segments.buffer] : []),
      ],
    ];
    replaceViewer(vertices);
    retained = true;
    return result;
  } finally {
    if (!retained) vertices?.free();
  }
}

export type ViewerRequest = Extract<
  WorkerRequest,
  {
    kind:
      | "canExportToolpaths"
      | "viewRange"
      | "viewColors"
      | "prepareViewerTextures"
      | "movesSlider"
      | "movesHigher"
      | "exportToolpathsObj";
  }
>;

export interface WireMovesView extends Omit<MovesView, "colors"> {
  colorKey?: string;
  colors?: Uint8Array<ArrayBuffer>;
}

function applyRenderSettings(vertices: VertexBuffers, request: ViewerRequest) {
  if (request.kind !== "viewColors" && request.kind !== "movesHigher") return;
  vertices.setDimPreviousLayers(request.dimPreviousLayers ?? false);
  vertices.setDimPreviousLayersBrightness(request.dimBrightness ?? 0.4);
  vertices.setTranslucentFilaments(request.translucent ?? true);
}

export function handleViewer(
  request: ViewerRequest,
  onChunk?: (chunk: Uint8Array<ArrayBuffer>) => void,
): [unknown, Transferable[]] {
  switch (request.kind) {
    case "canExportToolpaths":
      return [viewer?.canExportToolpaths() ?? false, []];
    case "viewRange": {
      if (!viewer) throw new Error("No toolpaths: slice a project first");
      viewerColorEpoch++;
      const { layers, visibleRoles, visibleOptions } = request;
      return [[...viewer.viewRange(layers[0], layers[1], visibleRoles, visibleOptions)], []];
    }
    case "viewColors": {
      if (!viewer) throw new Error("No toolpaths: slice a project first");
      const { viewType, visibleRoles, visibleOptions } = request;
      applyRenderSettings(viewer, request);
      const colors = readColors(viewer, viewType, visibleRoles, visibleOptions);
      const value: ViewColors = {
        colors,
        range: JSON.parse(viewer.colorRange(viewType)) as ColorRange | null,
        colorsProbe: colorsProbe(viewer, colors),
      };
      return [value, [colors.buffer]];
    }
    case "prepareViewerTextures":
      viewerColorEpoch++;
      prepareViewerTextures(request.maxTextureSize, {
        probes: request.probes,
        includeRawArrays: request.includeRawArrays,
      });
      return [undefined, []];
    case "movesSlider": {
      if (!viewer) throw new Error("No toolpaths: slice a project first");
      viewerColorEpoch++;
      const { layers, visibleRoles, visibleOptions, higher } = request;
      if (higher !== undefined) viewer.setMovesHigher(higher);
      const [lower, high, count] = viewer.movesSlider(layers[0], layers[1], visibleRoles, visibleOptions);
      const gcodeIds = readRanges(new Uint32Array(count), 1, (first, size) => viewer!.sliderGcodeIdsRange(first, size));
      const value: MovesSlider = { thumbs: [lower, high], gcodeIds };
      return [value, [value.gcodeIds.buffer]];
    }
    case "exportToolpathsObj": {
      if (!viewer) throw new Error("No toolpaths: slice a project first");
      if (!onChunk) throw new Error("exportToolpathsObj requires a chunk callback");
      const value = viewer.exportToolpathsObj(request.filename, (chunk: Uint8Array) => onChunk(owned(chunk))) as {
        names: string[];
        size: number;
      };
      return [value, []];
    }
    case "movesHigher": {
      if (!viewer) throw new Error("No toolpaths: slice a project first");
      const { higher, viewType, visibleRoles, visibleOptions, cachedColors } = request;
      applyRenderSettings(viewer, request);
      const [lower, high] = viewer.setMovesHigher(higher);
      const range = [...viewer.setMovesRange()] as ViewRange;
      viewer.prepareVertexColors(viewType, visibleRoles, visibleOptions);
      const grayed = viewer.colorsTopLayerOnly();
      if (sentColorsEpoch !== viewerColorEpoch) {
        sentColorsEpoch = viewerColorEpoch;
        sentMovesColors.clear();
      }
      const settingsKey = `${request.dimPreviousLayers ? 1 : 0}:${request.dimBrightness ?? 0.4}:${request.translucent === false ? 0 : 1}`;
      const colorKey = `${viewerColorEpoch}:${viewType}:${visibleRoles}:${visibleOptions}:${grayed ? 1 : 0}:${settingsKey}`;
      const reuseColors = cachedColors === true && sentMovesColors.has(colorKey);
      const colors = reuseColors
        ? undefined
        : readRanges(new Uint8Array(4 * viewer.count), 4, (first, count) =>
            viewer!.vertexColorsRgbaRange(first, count),
          );
      const value: WireMovesView = {
        range,
        thumbs: [lower, high],
        ...readEnabled(viewer),
        ...(cachedColors === true ? { colorKey } : {}),
        ...(colors ? { colors, colorsProbe: colorsProbe(viewer, colors) } : {}),
        marker: null,
      };
      const [vertex, windowVertex] = viewer.toolMarker();
      // Runs on every range change, as update_sequential_view_current does, shown or not.
      const actualSpeed = JSON.parse(viewer.actualSpeedProfile()) as ActualSpeedProfile;
      if (vertex !== undefined) {
        const [elapsedSeconds, vertexSeconds] = viewer.markerTime(windowVertex);
        value.marker = { vertex, windowVertex, time: { elapsedSeconds, vertexSeconds }, actualSpeed };
      }
      if (!reuseColors) sentMovesColors.add(colorKey);
      return [value, [value.segments.buffer, value.options.buffer, ...(colors ? [colors.buffer] : [])]];
    }
  }
}
