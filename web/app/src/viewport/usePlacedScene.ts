import type { Scene } from "@ares-slicer/wasm";
import { useEffect, useMemo } from "react";
import { presetSliceBlocker } from "../state/presets";
import { applySessionConfig } from "../state/sessionConfig";
import { openStlSession } from "../state/stlSession";
import { useApp } from "../state/store";

/**
 * The scene both tabs draw, placed once for both as `View3D` and `Preview` share the one `Model`
 * (Plater.cpp:7935-7937). A session already open for the file keeps its model, edits and undo
 * history; a changed selection or draft only takes over the composed config/bed
 * (`Plater::on_config_change`).
 */
export function usePlacedScene(): Scene | null {
  const loaded = useApp((state) => state.scene);
  const sessionSettings = useApp((state) => state.sessionSettings);
  const file = useApp((state) => state.file);
  const selection = useApp((state) => state.presetSelection);
  const processDraft = useApp((state) => state.processDraft);
  const printerDraft = useApp((state) => state.printerDraft);
  const filamentDrafts = useApp((state) => state.filamentDrafts);
  const overrides = useApp((state) => state.overrides);
  const drafts = useMemo(
    () => ({ processDraft, printerDraft, filamentDrafts }),
    [processDraft, printerDraft, filamentDrafts],
  );
  useEffect(() => {
    const state = useApp.getState();
    const model = state.scene;
    if (!file || !model || (selection ? presetSliceBlocker(selection, model) : !model.settings)) return;
    let stale = false;
    const current = () => {
      const now = useApp.getState();
      return (
        now.processDraft === drafts.processDraft &&
        now.printerDraft === drafts.printerDraft &&
        now.filamentDrafts === drafts.filamentDrafts
      );
    };
    if (!current()) return;
    const openPlater = state.plater;
    if (openPlater) {
      const isCurrent = () =>
        !stale && current() && useApp.getState().plater === openPlater && useApp.getState().file === file;
      void applySessionConfig(openPlater, model, selection, overrides, isCurrent).catch(() => undefined);
    } else if (selection) {
      void openStlSession(file, model, selection).catch(() => undefined);
    }
    return () => {
      stale = true;
    };
  }, [file, selection, drafts, overrides]);
  // An opened project keeps its own settings; under selected presets the plate shows the session's.
  return useMemo(() => {
    if (!loaded || !sessionSettings || (loaded.settings && !selection)) return loaded;
    return { ...loaded, settings: sessionSettings };
  }, [loaded, selection, sessionSettings]);
}
