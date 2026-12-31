import { create } from "zustand";
import type { PaintPressTarget } from "../viewport/paintedVolumes";
import type { PaintStepResult } from "@ares-slicer/wasm";
import { applyLayout } from "./plates";
import { useApp } from "./store";
import { discardSnapshot, takeSnapshot } from "./undoRedo";

export type FuzzyTool = "circle" | "sphere" | "triangle" | "fill";

/**
 * GLGizmoFuzzySkin's brush (`GLGizmoFuzzySkin.cpp:84-88, 200-260`): Circle default, Sphere,
 * Triangle pointer and Fill smart fill (angle 30); no other settings.
 */
export const useFuzzyBrush = create<{ tool: FuzzyTool; radius: number; smartFillAngle: number }>(() => ({
  tool: "circle",
  radius: 1,
  smartFillAngle: 30,
}));

/**
 * A fuzzy press: left paints state 1, right erases (state 0), Shift erases; the snapshot name checks
 * only Shift, so an unshifted right erase still says "Add fuzzy skin" (`GLGizmoFuzzySkin.hpp:37`,
 * `GLGizmoFuzzySkin.cpp:404-422`).
 */
export async function paintFuzzyPress({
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
  const brush = useFuzzyBrush.getState();
  const state = erase || button === 2 ? 0 : 1;
  const tool = brush.tool === "fill" ? "smartFill" : brush.tool;
  return plater.paintFacets(object, volume, "fuzzy", {
    triangle,
    hit,
    tool,
    state,
    instance,
    previous: undefined,
    camera,
    radius: brush.radius,
    smartFillAngle: brush.smartFillAngle,
    overhangThresholdDeg: 0,
    upDirection: [0, 0, 1],
    samples: samples?.map((sample) => ({ volume: sample.volume, triangle: sample.triangle, hit: sample.hit })),
  });
}

/** "Erase all" (`GLGizmoFuzzySkin.cpp:295`): every model part on the fuzzy channel under one snapshot. */
export async function eraseAllFuzzy(object: number) {
  const { plater, currentPlate } = useApp.getState();
  if (!plater) return;
  takeSnapshot("Reset selection", true);
  try {
    const layout = await plater.erasePaint(object, "fuzzy");
    if (useApp.getState().plater === plater) applyLayout(layout, currentPlate);
  } catch (error) {
    if (useApp.getState().plater === plater) await discardSnapshot();
    throw error;
  }
}

/** The fuzzy warning link sets the object override `fuzzy_skin = none` ("Painted only", `GLGizmoFuzzySkin.cpp:321-355`). */
export async function enablePaintedFuzzySkin(object: number) {
  const { plater, currentPlate, scene } = useApp.getState();
  const index = scene?.objects.findIndex(({ id }) => id === object) ?? -1;
  if (!plater || index < 0) return;
  const layout = await plater.setObjectOption(index, "fuzzy_skin", "none");
  if (useApp.getState().plater === plater) applyLayout(layout, currentPlate);
}
