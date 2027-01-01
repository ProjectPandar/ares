import { describe, expect, test } from "bun:test";
import { colorsProbe, packTextures, prepareViewerTextures } from "../packages/ares-wasm-js/src/toolpathTextures.ts";

const EMPTY_ARRAYS = {
  values: new Float32Array(0),
  ids: new Uint32Array(0),
  tags: new Uint8Array(0),
  options: new Uint8Array(0),
  colors: new Uint8Array(0),
  heightsWidths: new Float32Array(0),
  segmentPositions: new Float32Array(0),
  segmentAngles: new Float32Array(0),
};

/**
 * Failure inventory for empty toolpath texture packing:
 * 1. `packTextures` divides `0 / 0` when `vertexCount === 0`, returning `extent: [0, NaN]`.
 * 2. `packTextures` with probes enabled on empty toolpaths fails to record empty `drawnSegments`
 *    and FNV-1a `"0:811c9dc5"` probes for subsequent `colorsProbe` calls.
 */
describe("empty toolpath texture packing", () => {
  test("packTextures returns [0, 0] extent and valid empty probes for zero vertices", () => {
    prepareViewerTextures(4096, { probes: true });
    const vertices = { count: 0 };
    const textures = packTextures(vertices, EMPTY_ARRAYS);
    expect(textures).toBeDefined();
    expect(textures.extent).toEqual([0, 0]);
    expect(Number.isNaN(textures.extent[1])).toBe(false);
    expect(textures.positions.length).toBe(0);
    expect(textures.heightsWidthsAngles.length).toBe(0);
    expect(textures.segments.length).toBe(0);
    expect(textures.probes).toEqual({
      sizes: "0:811c9dc5",
      geometry: "0:811c9dc5",
      colors: "0:811c9dc5",
    });
    expect(colorsProbe(vertices, new Uint8Array(0))).toBe("0:811c9dc5");
  });

  test("prepareViewerTextures rejects non-positive, fractional, or non-finite maxTextureSize without mutating state", () => {
    prepareViewerTextures(256, { probes: true });
    for (const bad of [0, -1, Number.NaN, Number.POSITIVE_INFINITY, Number.NEGATIVE_INFINITY, 1.5]) {
      expect(() => prepareViewerTextures(bad, { probes: false })).toThrow(RangeError);
    }
    // Prior valid configuration (256, probes: true) remains intact after rejected calls.
    const vertices = {
      count: 2,
      positionsVec4Range: () => new Float32Array([0, 0, 0.1, 0, 10, 0, 0.1, 0]),
      segmentPositionsRange: () => new Float32Array([0, 0, 0.1, 10, 0, 0.1]),
      heightsWidthsRange: () => new Float32Array([0.2, 0.4, 0.2, 0.4]),
      segmentAnglesRange: () => new Float32Array([0, 0]),
    };
    const values = new Float32Array(32);
    values[16] = 10;
    const arrays = {
      values,
      ids: new Uint32Array([0, 0, 1, 0]),
      tags: new Uint8Array([0, 10, 0, 0, 0, 10, 0, 0]),
      options: new Uint8Array([255, 255]),
      colors: new Uint8Array([255, 0, 0, 255, 0, 255, 0, 255]),
      heightsWidths: new Float32Array([0.2, 0.4, 0.2, 0.4]),
      segmentPositions: new Float32Array([0, 0, 0.1, 10, 0, 0.1]),
      segmentAngles: new Float32Array([0, 0]),
    };
    const textures = packTextures(vertices, arrays);
    expect(textures).toBeDefined();
    expect(textures.extent).toEqual([2, 1]);
    expect(textures.positions.length).toBe(8);
    expect(textures.segments).toEqual(new Uint32Array([0]));
    expect(textures.probes).toBeDefined();
  });

  test("packTextures carries the joint flag from the Vec4 positions into position_tex w", () => {
    prepareViewerTextures(256, { probes: false });
    const vertices = {
      count: 2,
      positionsVec4Range: () => new Float32Array([0, 0, 0.1, 10.5, 1, 0, 0.1, 10]),
      segmentPositionsRange: () => new Float32Array([0, 0, 0.1, 1, 0, 0.1]),
      heightsWidthsRange: () => new Float32Array([0.2, 0.4, 0.2, 0.4]),
      segmentAnglesRange: () => new Float32Array([0, 0]),
    };
    const arrays = {
      ...EMPTY_ARRAYS,
      values: new Float32Array(32),
      ids: new Uint32Array([0, 10, 1, 10]),
      tags: new Uint8Array([0, 10, 0, 0, 0, 10, 0, 0]),
      options: new Uint8Array([255, 255]),
      colors: new Uint8Array([255, 0, 0, 255, 0, 255, 0, 255]),
    };
    const textures = packTextures(vertices, arrays);
    expect(textures).toBeDefined();
    expect(Array.from(textures.positions)).toEqual(Array.from(new Float32Array([0, 0, 0.1, 10.5, 1, 0, 0.1, 10])));
  });
});
