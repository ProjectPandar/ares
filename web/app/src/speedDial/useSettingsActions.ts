import { useEffect, useState } from "react";
import { settingsSearchCatalogJson } from "../sidebar/settingsSearchCatalog";
import { slicer } from "../state/slicer";
import { useApp } from "../state/store";
import type { SpeedDialAction } from "./actions";
import { settingsActionsFromCatalog } from "./settings";

export function useSettingsActions(): { actions: SpeedDialAction[]; ready: boolean } {
  const defs = useApp((state) => state.configDefs);
  const scene = useApp((state) => state.scene);
  const printerPanel = useApp((state) => state.printerPanel);
  const [state, setState] = useState<{ actions: SpeedDialAction[]; ready: boolean }>({ actions: [], ready: false });
  const extruderCount = Array.isArray(scene?.settings?.printer?.nozzle_diameter)
    ? scene.settings.printer.nozzle_diameter.length
    : (printerPanel?.nozzleDiameters.length ?? 1);
  useEffect(() => {
    if (!defs.size) return;
    let stale = false;
    const catalog = settingsSearchCatalogJson(defs, extruderCount);
    void slicer.searchSettings(catalog, "", "develop", "all").then(
      (matches) => {
        if (!stale) setState({ actions: settingsActionsFromCatalog(catalog, matches), ready: true });
      },
      () => {
        if (!stale) setState({ actions: [], ready: true });
      },
    );
    return () => {
      stale = true;
    };
  }, [defs, extruderCount]);
  return state;
}
