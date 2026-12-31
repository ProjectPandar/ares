import { PlaterGeometryMethods } from "./platerGeometry.js";
import type { PlaterSessionHandle } from "./platerSessionHandle.js";
import type { PaintChannel, PlaterLayout } from "./types.js";
import type { PaintToolChannel } from "./textureDisplacementProtocol.js";

/**
 * One painting press (`GLGizmoPainterBase::gizmo_event` LeftDown): mesh triangle `triangle` of a model part
 * at `hit` in the part's mesh coordinates. For Color, `state` is the filament number, 0 erasing (Shift).
 */
export interface PaintPress {
  triangle: number;
  hit: [number, number, number];
  tool: "triangle" | "fill" | "circle" | "sphere" | "smartFill" | "heightRange";
  state: number;
  /** Active instance index of the selected object (brush tools). */
  instance?: number;
  /** Previous hit of the same stroke, for a capsule drag segment. */
  previous?: { triangle: number; hit: [number, number, number] };
  /** World camera position (Circle/Sphere/Capsule cursors). */
  camera?: [number, number, number];
  /** Brush radius in world millimetres. */
  radius?: number;
  /** Height Range slab height in millimetres. */
  height?: number;
  /** Support/Fuzzy Smart Fill angle in degrees. */
  smartFillAngle?: number;
  /** Highlight overhang threshold in degrees; 0 disables the filter. */
  overhangThresholdDeg?: number;
  upDirection?: [number, number, number];
  /** Ray hits sampled along the drag from the current screen position back to the last one. */
  samples?: { volume: number; triangle: number; hit: [number, number, number] }[];
  /** Texture-displacement layer slot, set by the texture channel call. */
  slot?: number;
}

/** The painted leaves of one touched model part, for live drawing before release. */
export interface PaintStepResult extends PaintedFacets {
  volume: number;
}

/** A model part's painted leaves by state (`TriangleSelector::get_facets`); an empty painting has none. */
export interface PaintedFacets {
  /** The channel painting's timestamp, as `SceneVolume.paintTimestamps[channel]`. */
  timestamp: number;
  /** The leaf count of each state 0 to the channel maximum (Color: states 0..=32). */
  counts: Uint32Array;
  /** Three xyz corners per leaf in the part's mesh coordinates, by state. */
  positions: Float32Array;
}

/** A plater session's facet-painting brush (`GLGizmoPainterBase`). */
export class PlaterPaintMethods extends PlaterGeometryMethods {
  protected constructor(...args: ConstructorParameters<typeof PlaterSessionHandle>) {
    super(...args);
  }

  /** A press on model part `volume` (a `SceneVolume.id`) of scene object `object` (a `SceneObject.id`). */
  async paintFacets(
    object: number,
    volume: number,
    channel: PaintToolChannel,
    press: PaintPress,
    slot?: number,
  ): Promise<PaintStepResult[]> {
    const request = {
      kind: "platerPaintStep",
      sessionId: this.sessionId,
      object,
      volume,
      channel,
      press: slot === undefined ? press : { ...press, slot },
    } as const;
    return (await this.request(request)) as PaintStepResult[];
  }

  /** Opens the painting tool on scene object `object` and channel: loads one live selector per model part. */
  async beginPaintTool(object: number, channel: PaintToolChannel, slot?: number): Promise<PlaterLayout> {
    const edit = { op: "beginPaintTool", object, channel, ...(slot === undefined ? {} : { slot }) } as const;
    return (await this.request({ kind: "platerEdit", sessionId: this.sessionId, edit })) as PlaterLayout;
  }

  /** Stroke end on `object`: serialises every changed live selector into its painting as one edit. */
  async releasePaint(object: number, channel: PaintToolChannel, slot?: number): Promise<PlaterLayout> {
    const edit = { op: "releasePaint", object, channel, ...(slot === undefined ? {} : { slot }) } as const;
    return (await this.request({ kind: "platerEdit", sessionId: this.sessionId, edit })) as PlaterLayout;
  }

  /** Gap Fill Apply (`GLGizmoPainterBase.cpp:408-417`): recolours fragments below `gapArea` on `object`. */
  async gapFill(object: number, channel: PaintChannel, gapArea: number): Promise<PlaterLayout> {
    const edit = { op: "gapFill", object, channel, gapArea } as const;
    return (await this.request({ kind: "platerEdit", sessionId: this.sessionId, edit })) as PlaterLayout;
  }

  /** Drops the live selectors of `object` on `channel` when the painting tool closes. */
  async closePaintTool(object: number, channel: PaintToolChannel, slot?: number): Promise<PlaterLayout> {
    const edit = { op: "closePaintTool", object, channel, ...(slot === undefined ? {} : { slot }) } as const;
    return (await this.request({ kind: "platerEdit", sessionId: this.sessionId, edit })) as PlaterLayout;
  }

  /** "Erase all" on scene object `object`: every model part's painting on `channel` is cleared. */
  async erasePaint(object: number, channel: PaintChannel): Promise<PlaterLayout> {
    const edit = { op: "erasePaint", object, channel } as const;
    return (await this.request({ kind: "platerEdit", sessionId: this.sessionId, edit })) as PlaterLayout;
  }

  /** The painted leaves of volume `volume` of scene object `object`, to draw its painting. */
  async paintedFacets(
    object: number,
    volume: number,
    channel: PaintToolChannel,
    slot?: number,
  ): Promise<PaintedFacets> {
    const request = {
      kind: "platerPaintedFacets",
      sessionId: this.sessionId,
      object,
      volume,
      channel,
      ...(slot === undefined ? {} : { slot }),
    } as const;
    return (await this.request(request)) as PaintedFacets;
  }
}
