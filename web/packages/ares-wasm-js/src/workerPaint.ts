import type { PaintedFacets } from "./platerPaint.js";
import type { PlaterSession } from "./wasm/ares_wasm.js";

/** A model part's painted leaves, their arrays transferred. */
export function paintedFacets(session: PlaterSession, object: number, volume: number): [PaintedFacets, Transferable[]] {
  const data = session.paintedFacets(object, volume);
  const facets = { timestamp: data.timestamp, counts: data.takeCounts(), positions: data.takePositions() };
  data.free();
  return [facets, [facets.counts.buffer, facets.positions.buffer]];
}
