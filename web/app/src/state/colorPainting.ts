import { create } from "zustand";
import type { PaintPressTarget } from "../viewport/paintedVolumes";
import type { PaintStepResult } from "@ares-slicer/wasm";
import { applyLayout } from "./plates";
import { useApp } from "./store";
import { discardSnapshot, takeSnapshot } from "./undoRedo";

export type PaintTool = "triangle" | "fill" | "gapFill";

/**
 * The Color Painting gizmo's brush: the 1-based filament of the Filaments row, the first on opening
 * (`init_extruders_data`, GLGizmoMmuSegmentation.cpp:110-123), and the tool.
 */
export const useColorBrush = create<{ filament: number; tool: PaintTool }>(() => ({ filament: 1, tool: "triangle" }));

/**
 * A press of the brush, under its one snapshot (GLGizmoMmuSegmentation.cpp:834-843, GLGizmoPainterBase.cpp:1026-1036):
 * the 0-based filament names it, and Shift paints state NONE.
 */
export async function paintPress({
  object,
  volume,
  triangle,
  hit,
  erase,
  button,
  instance,
  camera,
  samples,
}: PaintPressTarget): Promise<PaintStepResult | undefined> {
  if (button === 2) return undefined;
  const { plater } = useApp.getState();
  if (!plater) return undefined;
  const { filament, tool } = useColorBrush.getState();
  if (tool === "gapFill") return undefined;
  return plater.paintFacets(object, volume, "color", {
    triangle,
    hit,
    tool,
    state: erase ? 0 : filament,
    instance,
    camera,
    samples: samples?.map((sample) => ({ volume: sample.volume, triangle: sample.triangle, hit: sample.hit })),
  });
}

/** "Erase all" (GLGizmoMmuSegmentation.cpp:666-683): every model part of `object` reset under one snapshot. */
export async function eraseAllPaint(object: number) {
  const { plater, currentPlate } = useApp.getState();
  if (!plater) return;
  takeSnapshot("Reset selection", true);
  try {
    const layout = await plater.erasePaint(object, "color");
    if (useApp.getState().plater === plater) applyLayout(layout, currentPlate);
  } catch (error) {
    if (useApp.getState().plater === plater) await discardSnapshot();
    throw error;
  }
}
