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

export async function imexModeSettings(
  snapshot: Pick<AppState, "presetSelection" | "processDraft" | "overrides"> & { idexScene?: AppState["scene"] },
): Promise<PlateImexModesSettings | undefined> {
  const { file } = useApp.getState();
  const scene = snapshot.idexScene ?? useApp.getState().scene;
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
  snapshot?: Pick<AppState, "presetSelection" | "processDraft" | "printerDraft" | "filamentDrafts" | "overrides"> & {
    idexScene?: AppState["scene"];
  },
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
      state.presetSelection === presetSelection &&
      state.processDraft === processDraft &&
      state.printerDraft === printerDraft &&
      state.filamentDrafts === filamentDrafts &&
      state.overrides === overrides
    );
  };
  try {
    const settings = await imexModeSettings({
      presetSelection,
      processDraft,
      overrides,
      idexScene: snapshot?.idexScene,
    });
    if (!isCurrent()) return;
    const plateImex = await plater.plateImexModes(settings);
    if (!isCurrent()) return;
    useApp.setState({ plateImex });
  } catch {
    if (isCurrent()) useApp.setState({ plateImex: null });
  }
}

/** Re-reads the IMEX modes whenever the selection, a draft, the plates or the filaments change. */
export function usePlateImexModes(enabled: boolean) {
  const plater = useApp((state) => state.plater);
  const file = useApp((state) => state.file);
  const hasScene = useApp((state) => state.scene !== null);
  // Only an IDEX/IQEX printer has per-plate states that follow the scene.
  const idexScene = useApp((state) => (state.plateImex?.isImex ? state.scene : null));
  const presetSelection = useApp((state) => state.presetSelection);
  const processDraft = useApp((state) => state.processDraft);
  const printerDraft = useApp((state) => state.printerDraft);
  const filamentDrafts = useApp((state) => state.filamentDrafts);
  const overrides = useApp((state) => state.overrides);
  useEffect(() => {
    if (!enabled) return;
    if (!plater || !file || !hasScene) {
      useApp.setState({ plateImex: null });
      return;
    }
    void loadPlateImexModes({ presetSelection, processDraft, printerDraft, filamentDrafts, overrides, idexScene });
  }, [
    enabled,
    plater,
    file,
    hasScene,
    idexScene,
    presetSelection,
    processDraft,
    printerDraft,
    filamentDrafts,
    overrides,
  ]);
}

/** The current pre-slice IMEX warning lines per plate (`collect_imex_warnings`). */
export async function imexWarningsForCurrentSettings(): Promise<string[][]> {
  const initial = useApp.getState();
  if (!initial.plater || !initial.file || !initial.scene) return [];
  const settings = await imexModeSettings({
    presetSelection: initial.presetSelection,
    processDraft: initial.processDraft,
    overrides: initial.overrides,
  });
  if (useApp.getState().plater !== initial.plater) return [];
  const modes = await initial.plater.plateImexModes(settings);
  return modes.plates.map((plate) => plate.warnings ?? []);
}
