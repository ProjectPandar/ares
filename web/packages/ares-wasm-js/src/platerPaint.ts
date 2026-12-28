import { PlaterGeometryMethods } from "./platerGeometry.js";
import type { PlaterSessionHandle } from "./platerSessionHandle.js";
import type { PaintChannel, PlaterLayout } from "./types.js";

/**
 * One painting press (`GLGizmoPainterBase::gizmo_event` LeftDown): mesh triangle `triangle` of a model part
 * at `hit` in the part's mesh coordinates. For Color, `state` is the filament number, 0 erasing (Shift).
 */
export interface PaintPress {
  triangle: number;
  hit: [number, number, number];
  tool: "triangle" | "fill";
  state: number;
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
  async paintFacets(object: number, volume: number, channel: PaintChannel, press: PaintPress): Promise<PlaterLayout> {
    const edit = { op: "paintFacets", object, volume, channel, press } as const;
    return (await this.request({ kind: "platerEdit", sessionId: this.sessionId, edit })) as PlaterLayout;
  }

  /** "Erase all" on scene object `object`: every model part's painting on `channel` is cleared. */
  async erasePaint(object: number, channel: PaintChannel): Promise<PlaterLayout> {
    const edit = { op: "erasePaint", object, channel } as const;
    return (await this.request({ kind: "platerEdit", sessionId: this.sessionId, edit })) as PlaterLayout;
  }

  /** The painted leaves of volume `volume` of scene object `object`, to draw its painting. */
  async paintedFacets(object: number, volume: number, channel: PaintChannel): Promise<PaintedFacets> {
    const request = { kind: "platerPaintedFacets", sessionId: this.sessionId, object, volume, channel } as const;
    return (await this.request(request)) as PaintedFacets;
  }
}
