import type { Scene } from "@ares-slicer/wasm";
import { useEffect } from "react";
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
  const file = useApp((state) => state.file);
  const selection = useApp((state) => state.presetSelection);
  const vendors = useApp((state) => state.vendors);
  const presetImports = useApp((state) => state.presetImports);
  const processDraft = useApp((state) => state.processDraft);
  const printerDraft = useApp((state) => state.printerDraft);
  const filamentDrafts = useApp((state) => state.filamentDrafts);
  useEffect(() => {
    const state = useApp.getState();
    const model = state.scene;
    if (!file || !model || !selection || presetSliceBlocker(selection, model)) return;
    let stale = false;
    const openPlater = state.plater;
    if (openPlater) {
      const isCurrent = () => !stale && useApp.getState().plater === openPlater && useApp.getState().file === file;
      void applySessionConfig(openPlater, model, selection, isCurrent, {
        processDraft,
        printerDraft,
        filamentDrafts,
      }).catch(() => undefined);
    } else {
      void openStlSession(file, model, selection, { vendors, presetImports }).catch(() => undefined);
    }
    return () => {
      stale = true;
    };
  }, [file, selection, vendors, presetImports, processDraft, printerDraft, filamentDrafts]);
  return loaded;
}
