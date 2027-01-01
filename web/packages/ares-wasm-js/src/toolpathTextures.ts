import type { VertexBuffers } from "./wasm/ares_wasm.js";
import type {
  EXTRUSION_ROLES,
  KIND_OPTION as KindOption,
  MOVE_TYPES,
  OptionMarkers,
  ToolpathTextures,
  VERTEX_VALUES,
  ViewerTextureOptions,
} from "./toolpaths.js";
import type { VertexArrays } from "./workerTransfer.js";

/** Index of `name` in the `as const` list `T`. */
type IndexOf<T extends readonly string[], name extends T[number]> = {
  [K in keyof T]: T[K] extends name ? K : never;
}[number] extends `${infer N extends number}`
  ? N
  : never;

// The worker bundle shares no runtime module with the client bundle; the types tie these values to the client constants.
const EXTRUDE: IndexOf<typeof MOVE_TYPES, "Extrude"> = 10;
const TRAVEL: IndexOf<typeof MOVE_TYPES, "Travel"> = 8;
const WIPE: IndexOf<typeof MOVE_TYPES, "Wipe"> = 9;
const CUSTOM: IndexOf<typeof EXTRUSION_ROLES, "Custom"> = 14;
const STRIDE: (typeof VERTEX_VALUES)["length"] = 16;
const HEIGHT: IndexOf<typeof VERTEX_VALUES, "height"> = 3;
const WIDTH: IndexOf<typeof VERTEX_VALUES, "width"> = 4;
const NO_OPTION = 255;
/** ORCA marker scale on Windows and Linux (libvgcode `Shaders.hpp:163-169`). */
const MARKER_SCALE = 1.5;
const KIND_OPTION: typeof KindOption = 32;
const CHUNK_SIZE = 1_048_576;

/** The texture extent limit of `AresSlicer.prepareViewerTextures`; until it is set, no textures are packed. */
let maxTextureSize: number | undefined;
/** Whether E2E FNV-1a probes are computed and returned with packed textures and recolors. */
let probesEnabled = false;
/** Whether raw 24 B/vertex arrays (`heightsWidths`, `segmentPositions`, `segmentAngles`) are also kept alongside packed textures. */
let keepRawArrays = false;
/** End vertex of each drawn segment of the packed vertices, for the colors probe of their later colors. */
const drawnSegments = new WeakMap<VertexBuffers, Uint32Array>();

export function prepareViewerTextures(size: number, options?: ViewerTextureOptions) {
  if (!Number.isInteger(size) || size < 1) {
    throw new RangeError(`maxTextureSize must be a positive integer, got ${size}`);
  }
  maxTextureSize = size;
  probesEnabled = options?.probes === true;
  keepRawArrays = options?.includeRawArrays === true;
}

export function rawSegmentArraysRequested(): boolean {
  return maxTextureSize === undefined || keepRawArrays;
}

/**
 * Per-vertex textures (`TextureData::set_positions`, `set_heights_widths_angles`,
 * `ViewerImpl.cpp:384-488`) and the drawn segments: one per extrude / travel /
 * wipe vertex from its predecessor (`ViewerImpl` segments).
 */
export function packTextures(vertices: VertexBuffers, arrays: VertexArrays): ToolpathTextures | undefined {
  if (maxTextureSize === undefined) return undefined;
  const { values, ids, tags, options, colors, heightsWidths, segmentPositions, segmentAngles } = arrays;
  const vertexCount = vertices.count;
  // libvgcode `width_height` (`ViewerImpl.cpp:352-361`): rows of up to the maximum texture size.
  const width = vertexCount === 0 ? 0 : Math.min(vertexCount, maxTextureSize);
  const extent: [number, number] = [width, width === 0 ? 0 : Math.ceil(vertexCount / width)];
  const size = extent[0] * extent[1];
  const positions = new Float32Array(size * 4);
  const heightsWidthsAngles = new Float32Array(size * 4);
  if (segmentPositions.length > 0) {
    for (let v = 0; v < vertexCount; v++) {
      const s3 = 3 * v;
      const s4 = 4 * v;
      const s2 = 2 * v;
      positions[s4] = segmentPositions[s3];
      positions[s4 + 1] = segmentPositions[s3 + 1];
      positions[s4 + 2] = segmentPositions[s3 + 2];
      positions[s4 + 3] = ids[s2 + 1];
      heightsWidthsAngles[s4] = heightsWidths[s2];
      heightsWidthsAngles[s4 + 1] = heightsWidths[s2 + 1];
      heightsWidthsAngles[s4 + 2] = segmentAngles[v];
      heightsWidthsAngles[s4 + 3] = tags[s4 + 1] === EXTRUDE ? tags[s4] : KIND_OPTION + options[v];
    }
  } else {
    for (let first = 0; first < vertexCount; first += CHUNK_SIZE) {
      const chunk = Math.min(CHUNK_SIZE, vertexCount - first);
      const segPos = vertices.segmentPositionsRange(first, chunk);
      const hw = vertices.heightsWidthsRange(first, chunk);
      const ang = vertices.segmentAnglesRange(first, chunk);
      for (let j = 0; j < chunk; j++) {
        const v = first + j;
        const s4 = 4 * v;
        const j3 = 3 * j;
        const j2 = 2 * j;
        positions[s4] = segPos[j3];
        positions[s4 + 1] = segPos[j3 + 1];
        positions[s4 + 2] = segPos[j3 + 2];
        positions[s4 + 3] = ids[2 * v + 1];
        heightsWidthsAngles[s4] = hw[j2];
        heightsWidthsAngles[s4 + 1] = hw[j2 + 1];
        heightsWidthsAngles[s4 + 2] = ang[j];
        heightsWidthsAngles[s4 + 3] = tags[s4 + 1] === EXTRUDE ? tags[s4] : KIND_OPTION + options[v];
      }
    }
  }
  const vertex = probesEnabled ? new Uint32Array(vertexCount) : null;
  const segment = new Uint32Array(vertexCount);
  // GCodeViewer::load paths box: every extrusion role except Custom (prime lines).
  const bounds = [Infinity, Infinity, Infinity, -Infinity, -Infinity, -Infinity];
  const expand = (at: number) => {
    for (let k = 0; k < 3; k++) {
      bounds[k] = Math.min(bounds[k], values[at + k]);
      bounds[k + 3] = Math.max(bounds[k + 3], values[at + k]);
    }
  };
  let count = 0;
  for (let i = 1; i < vertexCount; i++) {
    const type = tags[4 * i + 1];
    if (type !== EXTRUDE && type !== TRAVEL && type !== WIPE) continue;
    const a = (i - 1) * STRIDE;
    const b = i * STRIDE;
    if (values[a] === values[b] && values[a + 1] === values[b + 1] && values[a + 2] === values[b + 2]) continue;
    if (type === EXTRUDE && tags[4 * i] !== CUSTOM) {
      expand(a);
      expand(b);
    }
    if (vertex) vertex[count] = i;
    segment[count] = i - 1;
    count++;
  }
  const segments = count === vertexCount ? segment : segment.slice(0, count);
  let probes: ToolpathTextures["probes"];
  if (vertex) {
    const ends = count === vertexCount ? vertex : vertex.slice(0, count);
    drawnSegments.set(vertices, ends);
    probes = {
      sizes: segmentSizesProbe(ends, heightsWidthsAngles),
      geometry: segmentGeometryProbe(ends, positions, heightsWidthsAngles),
      colors: segmentColorsProbe(ends, colors),
    };
  }
  return {
    extent,
    positions,
    heightsWidthsAngles,
    segments,
    bounds,
    markers: packMarkers(arrays, vertexCount),
    ...(probes ? { probes } : {}),
  };
}

/**
 * The option markers of `OptionTemplate` (`Options_Vertex_Shader`, `Shaders.hpp:199-205`): the diamond is scaled by the
 * vertex width across and its height up, centred half a height below the vertex.
 */
function packMarkers({ values, ids, tags, options, colors }: VertexArrays, vertexCount: number): OptionMarkers {
  const isMarker = (i: number) => options[i] !== NO_OPTION && tags[4 * i + 1] !== TRAVEL && tags[4 * i + 1] !== WIPE;
  let count = 0;
  for (let i = 0; i < vertexCount; i++) if (isMarker(i)) count++;
  const markers: OptionMarkers = {
    vertices: new Uint32Array(count),
    centers: new Float32Array(3 * count),
    sizes: new Float32Array(2 * count),
    colors: new Uint8Array(3 * count),
    layers: new Float32Array(count),
    options: new Uint8Array(count),
  };
  let n = 0;
  for (let i = 0; i < vertexCount; i++) {
    if (!isMarker(i)) continue;
    const at = i * STRIDE;
    markers.vertices[n] = i;
    markers.centers[3 * n] = values[at];
    markers.centers[3 * n + 1] = values[at + 1];
    markers.centers[3 * n + 2] = values[at + 2] - 0.5 * values[at + HEIGHT];
    markers.sizes[2 * n] = MARKER_SCALE * values[at + HEIGHT];
    markers.sizes[2 * n + 1] = MARKER_SCALE * values[at + WIDTH];
    for (let k = 0; k < 3; k++) markers.colors[3 * n + k] = colors[4 * i + k];
    markers.layers[n] = ids[2 * i + 1];
    markers.options[n] = options[i];
    n++;
  }
  return markers;
}

/** The colors probe of `colors` over the drawn segments of `vertices`; none when probes are disabled or without textures. */
export function colorsProbe(vertices: VertexBuffers, colors: Uint8Array): string | undefined {
  if (!probesEnabled) return undefined;
  const ends = drawnSegments.get(vertices);
  return ends && segmentColorsProbe(ends, colors);
}

/** FNV-1a 32 over `bytes[from, to)`, continuing `hash`. */
function fnv(hash: number, bytes: Uint8Array, from: number, to: number) {
  for (let i = from; i < to; i++) hash = Math.imul(hash ^ bytes[i], 0x01000193);
  return hash;
}

const bytesOf = (array: Float32Array) => new Uint8Array(array.buffer, array.byteOffset, array.byteLength);

/** `count:hash` of the drawn segments, hashing `bytes[from(i), from(i) + length)` per segment ending at vertex `i`, pass by pass. */
function probe(vertices: Uint32Array, passes: [Uint8Array, (i: number) => number, number][]) {
  let hash = 0x811c9dc5;
  for (const [bytes, from, length] of passes) {
    for (const i of vertices) hash = fnv(hash, bytes, from(i), from(i) + length);
  }
  return `${vertices.length}:${(hash >>> 0).toString(16).padStart(8, "0")}`;
}

/**
 * E2E probe of the segment end sizes: segment count and the FNV-1a 32 hash of
 * the f32 bits `[start height, start width, end height, end width]` per segment.
 */
function segmentSizesProbe(vertices: Uint32Array, heightsWidthsAngles: Float32Array) {
  const bytes = bytesOf(heightsWidthsAngles);
  let hash = 0x811c9dc5;
  for (const i of vertices) {
    hash = fnv(hash, bytes, 16 * (i - 1), 16 * (i - 1) + 8);
    hash = fnv(hash, bytes, 16 * i, 16 * i + 8);
  }
  return `${vertices.length}:${(hash >>> 0).toString(16).padStart(8, "0")}`;
}

/**
 * E2E probe of the segment geometry inputs: segment count and the FNV-1a 32
 * hash of the f32 bytes of every start position, then every end position, then
 * every `[start angle, end angle]`.
 */
function segmentGeometryProbe(vertices: Uint32Array, positions: Float32Array, heightsWidthsAngles: Float32Array) {
  const posBytes = bytesOf(positions);
  const hwaBytes = bytesOf(heightsWidthsAngles);
  let hash = 0x811c9dc5;
  for (const i of vertices) hash = fnv(hash, posBytes, 16 * (i - 1), 16 * (i - 1) + 12);
  for (const i of vertices) hash = fnv(hash, posBytes, 16 * i, 16 * i + 12);
  for (const i of vertices) {
    hash = fnv(hash, hwaBytes, 16 * (i - 1) + 8, 16 * (i - 1) + 12);
    hash = fnv(hash, hwaBytes, 16 * i + 8, 16 * i + 12);
  }
  return `${vertices.length}:${(hash >>> 0).toString(16).padStart(8, "0")}`;
}

/**
 * E2E probe of the segment end colors: segment count and the FNV-1a 32 hash of
 * every start vertex RGB (first three channels of RGBA), then every end vertex RGB.
 */
function segmentColorsProbe(vertices: Uint32Array, colors: Uint8Array) {
  return probe(vertices, [
    [colors, (i) => 4 * (i - 1), 3],
    [colors, (i) => 4 * i, 3],
  ]);
}
