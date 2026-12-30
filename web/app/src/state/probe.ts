import { setPrinterOverride } from "./printerDraft";
import { presetEdits } from "./presetSlice";
import { deletePrinterPreset, savePrinterAs } from "./printerPresetActions";
import { useApp } from "./store";

export function installStateProbe() {
  const param = new URLSearchParams(window.location.search).get("probes");
  if (param === "0" || (param !== "1" && navigator.webdriver !== true)) return;
  (
    window as unknown as {
      aresStateProbe?: {
        setPrinterOverride: typeof setPrinterOverride;
        savePrinterAs: typeof savePrinterAs;
        deletePrinterPreset: typeof deletePrinterPreset;
        printerDraft: () => Record<string, unknown>;
        presetEdits: typeof presetEdits;
      };
    }
  ).aresStateProbe = {
    setPrinterOverride,
    savePrinterAs,
    deletePrinterPreset,
    printerDraft: () => useApp.getState().printerDraft,
    presetEdits,
  };
}
