import { create } from "zustand";
import type { PaintChannel } from "@ares-slicer/wasm";
import { applyLayout } from "./plates";
import { useApp } from "./store";
import { discardSnapshot, takeSnapshot } from "./undoRedo";

/** `TriangleSelectorPatch::gap_area` (`GLGizmoPainterBase.cpp:1387`), shared by Color and Support. */
export const useGapFill = create<{ gapArea: number }>(() => ({ gapArea: 0 }));

/** Ctrl+wheel on Gap Fill (`GLGizmoPainterBase.cpp:775-781`): ±0.2 in [0, 5]. */
export function wheelGapArea(step: number) {
  const gapArea = Math.min(5, Math.max(0, useGapFill.getState().gapArea + step * 0.2));
  useGapFill.setState({ gapArea: Math.round(gapArea * 100) / 100 });
}

/** Gap Fill Apply (`GLGizmoPainterBase.cpp:408-417`): snapshot `Gap fill`, recolour, one edit. */
export async function applyGapFill(object: number, channel: PaintChannel) {
  const { plater, currentPlate } = useApp.getState();
  if (!plater) return;
  takeSnapshot("Gap fill", true);
  try {
    const layout = await plater.gapFill(object, channel, useGapFill.getState().gapArea);
    if (useApp.getState().plater === plater) applyLayout(layout, currentPlate);
  } catch (error) {
    if (useApp.getState().plater === plater) await discardSnapshot();
    throw error;
  }
}
