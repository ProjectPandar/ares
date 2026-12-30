import { create } from "zustand";
import type { PaintPressTarget } from "../viewport/paintedVolumes";
import type { PaintStepResult } from "@ares-slicer/wasm";
import { applyLayout } from "./plates";
import { useApp } from "./store";
import { discardSnapshot, takeSnapshot } from "./undoRedo";

export type SupportTool = "circle" | "sphere" | "fill" | "gapFill";

/**
 * GLGizmoFdmSupports' brush: Circle, Sphere or Fill (`GLGizmoFdmSupports.cpp:279-420`); overhang highlight defaults
 * to 0 when auto supports are off (`get_selection_support_threshold_angle`, :532-546).
 */
export const useSupportBrush = create<{
  tool: SupportTool;
  radius: number;
  smartFillAngle: number;
  overhangOnly: boolean;
  highlightAngle: number;
  verticalOnly: boolean;
  horizontalOnly: boolean;
}>(() => ({
  tool: "circle",
  radius: 1,
  smartFillAngle: 30,
  overhangOnly: false,
  highlightAngle: 0,
  verticalOnly: false,
  horizontalOnly: false,
}));

/**
 * A press of the support brush under its snapshot (`GLGizmoFdmSupports::handle_snapshot_action_name`, :664-677):
 * left enforces state 1, right blocks state 2, Shift erases state 0.
 */
export async function paintSupportPress({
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
  const brush = useSupportBrush.getState();
  if (brush.tool === "gapFill") return undefined;
  const state = erase ? 0 : button === 2 ? 2 : 1;
  return plater.paintFacets(object, volume, "support", {
    triangle,
    hit,
    tool: brush.tool === "fill" ? "smartFill" : brush.tool,
    state,
    instance,
    previous: undefined,
    camera,
    radius: brush.radius,
    smartFillAngle: brush.smartFillAngle,
    overhangThresholdDeg: brush.overhangOnly ? brush.highlightAngle : 0,
    upDirection: [0, 0, 1],
    samples: samples?.map((sample) => ({ volume: sample.volume, triangle: sample.triangle, hit: sample.hit })),
  });
}

/** "Erase all" (GLGizmoFdmSupports.cpp:471-485): every model part of `object` reset under one snapshot. */
export async function eraseAllSupport(object: number) {
  const { plater, currentPlate } = useApp.getState();
  if (!plater) return;
  takeSnapshot("Reset selection", true);
  try {
    const layout = await plater.erasePaint(object, "support");
    if (useApp.getState().plater === plater) applyLayout(layout, currentPlate);
  } catch (error) {
    if (useApp.getState().plater === plater) await discardSnapshot();
    throw error;
  }
}
