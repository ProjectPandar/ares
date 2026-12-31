import type { RequestBody } from "./protocol.js";

/** The packed arrays of one Prepare-view center-of-mass marker set. */
export interface PackedCenterOfMassMarkers {
  markerId: number;
  count: number;
  /** `[kind, assembly, object, instance, plate]` stride 5; unset indices are `0xffffffff`. */
  headers: Uint32Array<ArrayBuffer>;
  /** Box min/max xyz, stride 6. */
  boxes: Float64Array<ArrayBuffer>;
  /** Box defined, stride 1. */
  boxFlags: Uint8Array<ArrayBuffer>;
  /** `[mass, volume, moment xyz, second xyz, cross xyz]` stride 11. */
  sums: Float64Array<ArrayBuffer>;
  /** Object names for object and body markers. */
  names: string[];
}

/**
 * Prepare-view center-of-mass markers (`GLCanvas3D::CenterOfMass::model_markers`,
 * `GLCanvas3D.cpp:1041-1158`). `transformedInstance` returns a new set with the
 * instance's world delta matrix (column-major 16 numbers) applied in core.
 */
export interface CenterOfMassMarkers {
  readonly count: number;
  readonly headers: Uint32Array<ArrayBuffer>;
  readonly boxes: Float64Array<ArrayBuffer>;
  readonly boxFlags: Uint8Array<ArrayBuffer>;
  readonly sums: Float64Array<ArrayBuffer>;
  readonly names: string[];
  transformedInstance(object: number, instance: number, delta: readonly number[]): Promise<CenterOfMassMarkers>;
  free(): Promise<void>;
}

type Call = (body: RequestBody) => Promise<unknown>;

export function wrapCenterOfMassMarkers(
  packed: PackedCenterOfMassMarkers,
  call: Call,
  sessionId: number,
): CenterOfMassMarkers {
  return {
    get count() {
      return packed.count;
    },
    get headers() {
      return packed.headers;
    },
    get boxes() {
      return packed.boxes;
    },
    get boxFlags() {
      return packed.boxFlags;
    },
    get sums() {
      return packed.sums;
    },
    get names() {
      return packed.names;
    },
    async transformedInstance(object, instance, delta) {
      const moved = (await call({
        kind: "platerCenterOfMassTransform",
        sessionId,
        markerId: packed.markerId,
        object,
        instance,
        delta: [...delta],
      })) as PackedCenterOfMassMarkers;
      return wrapCenterOfMassMarkers(moved, call, sessionId);
    },
    async free() {
      await call({ kind: "platerCenterOfMassFree", sessionId, markerId: packed.markerId });
    },
  };
}
