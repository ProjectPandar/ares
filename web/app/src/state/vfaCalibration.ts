import type { ProfileSliceOptions, VfaAdjustment } from "@ares-slicer/wasm";
import { extruderOverrides } from "./extruders";
import { overrideTokens, presetEdits as buildPresetEdits } from "./presetSlice";
import { presetCatalog } from "./presets";
import { useApp } from "./store";

export interface VfaParams {
  start: number;
  end: number;
  step: number;
  vfaLayerHeight: number;
  resize: boolean;
}

export type VfaAsk = (text: string, kind: "info" | "confirm") => Promise<boolean>;

/** Ask the core's `VFA_Test_Dlg::on_start` decision and show its message. */
export async function resolveVfaCalibration(
  params: VfaParams,
  autoAdjust: boolean,
  ask: VfaAsk,
): Promise<VfaParams | null> {
  const state = useApp.getState();
  const selection = state.presetSelection;
  if (!selection?.printer || !selection.process || selection.filaments.length === 0) return params;
  const catalog = await presetCatalog();
  const profiles = {
    machine: selection.printer,
    process: selection.process,
    filaments: selection.filaments,
  };
  const project = {
    ...(selection.bedType === undefined ? {} : { curr_bed_type: selection.bedType }),
    ...selection.filamentProject,
    ...extruderOverrides(selection, selection.filaments.length),
  };
  const overrides = await overrideTokens({ ...state.processDraft, ...project });
  const preset_edits = await buildPresetEdits(state.filamentDrafts, state.printerDraft, selection.printer);
  const options: ProfileSliceOptions = {
    seed: 0,
    placement: "none",
    overrides,
    ...(preset_edits.length ? { preset_edits } : {}),
  };
  const adjustment: VfaAdjustment = await catalog.vfaCalibrationAdjustment(
    profiles,
    options,
    params.start,
    params.end,
    params.step,
    params.resize,
    autoAdjust,
  );
  switch (adjustment.action) {
    case "nothing":
      return params;
    case "layerHeightReduced":
      await ask(adjustment.text, "info");
      return { ...params, vfaLayerHeight: adjustment.layerHeight };
    case "layerHeightAndEndLowered":
      if (!(await ask(adjustment.text, "confirm"))) return null;
      return { ...params, end: adjustment.end, vfaLayerHeight: adjustment.layerHeight };
    case "speedClamped":
      if (!(await ask(adjustment.text, "confirm"))) return null;
      return params;
  }
}
