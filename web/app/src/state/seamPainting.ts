import { create } from "zustand";
import type { PaintPressTarget } from "../viewport/paintedVolumes";
import type { PaintStepResult } from "@ares-slicer/wasm";
import { applyLayout } from "./plates";
import { useApp } from "./store";
import { discardSnapshot, takeSnapshot } from "./undoRedo";

export type SeamTool = "circle" | "sphere";

/**
 * GLGizmoSeam's brush (`GLGizmoSeam.cpp:69-110, 197-206`): Circle by default, Sphere second,
 * radius 1.00 and Vertical only; Seam overrides CursorRadiusMin to 0.05 (`GLGizmoSeam.hpp:66-74`).
 */
export const useSeamBrush = create<{ tool: SeamTool; radius: number; verticalOnly: boolean }>(() => ({
  tool: "circle",
  radius: 1,
  verticalOnly: false,
}));

/** A seam press: left state 1, right state 2, Shift state 0; drag repeats (`GLGizmoSeam.cpp:343-357`). */
export async function paintSeamPress({
  object,
  volume,
  instance,
  triangle,
  hit,
  erase,
  button,
  camera,
  samples,
}: PaintPressTarget): Promise<PaintStepResult[] | undefined> {
  const { plater } = useApp.getState();
  if (!plater) return undefined;
  const brush = useSeamBrush.getState();
  const state = erase ? 0 : button === 2 ? 2 : 1;
  return plater.paintFacets(object, volume, "seam", {
    triangle,
    hit,
    tool: brush.tool,
    state,
    instance,
    previous: undefined,
    camera,
    radius: brush.radius,
    smartFillAngle: 30,
    overhangThresholdDeg: 0,
    upDirection: [0, 0, 1],
    samples: samples?.map((sample) => ({ volume: sample.volume, triangle: sample.triangle, hit: sample.hit })),
  });
}

/** "Erase all" (`GLGizmoSeam.cpp:245`): every model part on the seam channel under one snapshot. */
export async function eraseAllSeam(object: number) {
  const { plater, currentPlate } = useApp.getState();
  if (!plater) return;
  takeSnapshot("Reset selection", true);
  try {
    const layout = await plater.erasePaint(object, "seam");
    if (useApp.getState().plater === plater) applyLayout(layout, currentPlate);
  } catch (error) {
    if (useApp.getState().plater === plater) await discardSnapshot();
    throw error;
  }
}
