import { PlaterGeometryMethods } from "./platerGeometry.js";
import type { PlaterSessionHandle } from "./platerSessionHandle.js";
import type { PlaterLayout } from "./types.js";

/**
 * One Color Painting press (`GLGizmoPainterBase::gizmo_event` LeftDown): mesh triangle `triangle` of a model part
 * at `hit` in the part's mesh coordinates. `state` is the filament number, 0 erasing (Shift).
 */
export interface PaintPress {
  triangle: number;
  hit: [number, number, number];
  tool: "triangle" | "fill";
  state: number;
}

/** A model part's painted leaves by state (`TriangleSelector::get_facets`); an empty painting has none. */
export interface PaintedFacets {
  /** The painting's timestamp, as `SceneVolume.paintTimestamp`. */
  timestamp: number;
  /** The leaf count of each state 0 to 16. */
  counts: Uint32Array;
  /** Three xyz corners per leaf in the part's mesh coordinates, by state. */
  positions: Float32Array;
}

/** A plater session's Color Painting brush (`GLGizmoMmuSegmentation`). */
export class PlaterPaintMethods extends PlaterGeometryMethods {
  protected constructor(...args: ConstructorParameters<typeof PlaterSessionHandle>) {
    super(...args);
  }

  /** A press on model part `volume` (a `SceneVolume.id`) of scene object `object` (a `SceneObject.id`). */
  async paintFacets(object: number, volume: number, press: PaintPress): Promise<PlaterLayout> {
    const edit = { op: "paintFacets", object, volume, press } as const;
    return (await this.request({ kind: "platerEdit", sessionId: this.sessionId, edit })) as PlaterLayout;
  }

  /** "Erase all" on scene object `object`: every model part's painting is cleared. */
  async erasePaint(object: number): Promise<PlaterLayout> {
    const edit = { op: "erasePaint", object } as const;
    return (await this.request({ kind: "platerEdit", sessionId: this.sessionId, edit })) as PlaterLayout;
  }

  /** The painted leaves of volume `volume` of scene object `object`, to draw its painting. */
  async paintedFacets(object: number, volume: number): Promise<PaintedFacets> {
    const request = { kind: "platerPaintedFacets", sessionId: this.sessionId, object, volume } as const;
    return (await this.request(request)) as PaintedFacets;
  }
}
