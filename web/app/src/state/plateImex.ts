/**
 * The edited printer/process IDEX/IQEX state (`Plater::select_plate_by_hover_id`): one query over
 * the composed presets or option overrides, refreshed when the selection, drafts, plates or
 * filaments change; late answers are dropped.
 */
import type { PlateImexModesSettings } from "@ares-slicer/wasm";
import { useEffect } from "react";
import { presetCatalog } from "./presetCatalog";
import { overrideTokens, profileSliceRequest } from "./presetSlice";
import { FROM_PROJECT } from "./projectPresets";
import { type AppState, useApp } from "./store";

async function imexModeSettings(
  snapshot: Pick<AppState, "presetSelection" | "processDraft" | "overrides">,
): Promise<PlateImexModesSettings | undefined> {
  const { file, scene } = useApp.getState();
  if (!file || !scene) return undefined;
  if (snapshot.presetSelection) {
    const { profiles, request } = await profileSliceRequest(scene, snapshot.presetSelection, snapshot.processDraft);
    return [await presetCatalog(), profiles, request];
  }
  const tokens = await overrideTokens(snapshot.overrides);
  if (file.kind === "stl-batch" || file.kind === "step") return tokens;
  return [await presetCatalog(), FROM_PROJECT, { seed: 0, placement: "none", overrides: tokens }];
}

/** Loads the session's IMEX modes for the current edited presets. */
export async function loadPlateImexModes(
  snapshot?: Pick<AppState, "presetSelection" | "processDraft" | "printerDraft" | "filamentDrafts" | "overrides">,
) {
  const initial = useApp.getState();
  const { plater } = initial;
  if (!plater || !initial.file || !initial.scene) {
    useApp.setState({ plateImex: null });
    return;
  }
  const presetSelection = snapshot?.presetSelection ?? initial.presetSelection;
  const processDraft = snapshot?.processDraft ?? initial.processDraft;
  const printerDraft = snapshot?.printerDraft ?? initial.printerDraft;
  const filamentDrafts = snapshot?.filamentDrafts ?? initial.filamentDrafts;
  const overrides = snapshot?.overrides ?? initial.overrides;
  const isCurrent = () => {
    const state = useApp.getState();
    return (
      state.plater === plater &&
      state.file === initial.file &&
      state.scene === initial.scene &&
      state.presetSelection === presetSelection &&
      state.processDraft === processDraft &&
      state.printerDraft === printerDraft &&
      state.filamentDrafts === filamentDrafts &&
      state.overrides === overrides
    );
  };
  try {
    const settings = await imexModeSettings({ presetSelection, processDraft, overrides });
    if (!isCurrent()) return;
    const plateImex = await plater.plateImexModes(settings);
    if (!isCurrent()) return;
    useApp.setState({ plateImex });
  } catch (error) {
    console.error("plateImex query failed", error);
    if (isCurrent()) useApp.setState({ plateImex: null });
  }
}

/** Re-reads the IMEX modes whenever the selection, a draft, the plates or the filaments change. */
export function usePlateImexModes(enabled: boolean) {
  const plater = useApp((state) => state.plater);
  const file = useApp((state) => state.file);
  const scene = useApp((state) => state.scene);
  const presetSelection = useApp((state) => state.presetSelection);
  const processDraft = useApp((state) => state.processDraft);
  const printerDraft = useApp((state) => state.printerDraft);
  const filamentDrafts = useApp((state) => state.filamentDrafts);
  const overrides = useApp((state) => state.overrides);
  useEffect(() => {
    if (!enabled) return;
    if (!plater || !file || !scene) {
      useApp.setState({ plateImex: null });
      return;
    }
    void loadPlateImexModes({ presetSelection, processDraft, printerDraft, filamentDrafts, overrides });
  }, [enabled, plater, file, scene, presetSelection, processDraft, printerDraft, filamentDrafts, overrides]);
}
