import { useEffect, useState } from "react";
import { loadVendorAsset } from "@ares-slicer/profiles";
import { loadBedFile } from "../state/bedFiles";
import { presetCatalog } from "../state/presetCatalog";
import { overrideTokens } from "../state/presetSlice";
import { useApp } from "../state/store";
import { parseBedModel, type BedModelAsset } from "./bedModel";

/** Loads the selected printer's bed STL on demand: vendor package asset or stored custom file. */
export function useBedModel(): BedModelAsset | null {
  const selection = useApp((state) => state.presetSelection);
  const scene = useApp((state) => state.scene);
  const printerDraft = useApp((state) => state.printerDraft);
  const printer = selection?.printer ?? String(scene?.settings?.printer?.printer_settings_id ?? "");
  const [asset, setAsset] = useState<BedModelAsset | null>(null);

  useEffect(() => {
    let stale = false;
    void (async () => {
      if (!printer) {
        if (!stale) setAsset(null);
        return;
      }
      try {
        const catalog = await presetCatalog();
        const edits = await overrideTokens(printerDraft);
        const assets = await catalog.bedAssets(printer, edits);
        const model = assets.model;
        if (!model) {
          if (!stale) setAsset(null);
          return;
        }
        const bytes =
          model.kind === "vendor" ? await loadVendorAsset(model.vendor, model.file) : await loadBedFile(model.value);
        if (!bytes) {
          if (!stale) setAsset(null);
          return;
        }
        const file = model.kind === "vendor" ? model.file : model.value;
        const parsed = parseBedModel(bytes, file, `${printer}:${model.kind}:${file}:${JSON.stringify(edits)}`);
        if (stale) {
          parsed?.geometry.dispose();
          return;
        }
        setAsset(parsed);
      } catch {
        if (!stale) setAsset(null);
      }
    })();
    return () => {
      stale = true;
    };
  }, [printer, printerDraft]);

  return asset;
}
