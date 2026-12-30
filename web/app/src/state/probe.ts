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
        savePrinterAs: (
          source: string,
          name: string,
          options?: import("@ares-slicer/wasm").PresetSaveOptions,
        ) => Promise<void>;
        deletePrinterPreset: typeof deletePrinterPreset;
        printerDraft: () => Record<string, unknown>;
        presetEdits: typeof presetEdits;
      };
    }
  ).aresStateProbe = {
    setPrinterOverride,
    savePrinterAs: (source: string, name: string, options?: import("@ares-slicer/wasm").PresetSaveOptions) =>
      savePrinterAs(source, name, options),
    deletePrinterPreset,
    printerDraft: () => useApp.getState().printerDraft,
    presetEdits,
  };
}
