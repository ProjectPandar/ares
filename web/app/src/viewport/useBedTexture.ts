import { useEffect, useState } from "react";
import type * as THREE from "three";
import { loadBedTypeAsset, loadVendorAsset } from "@ares-slicer/profiles";
import { loadBedFile } from "../state/bedFiles";
import { presetCatalog } from "../state/presetCatalog";
import { overrideTokens } from "../state/presetSlice";
import { useApp } from "../state/store";
import { bedFromSettings } from "./bedShape";
import { loadBedTexture, type BedTextureAsset, type BedTexturePart } from "./bedTexture";

type PartSpec = [x: number, y: number, w: number, h: number, file: string];

/** `PartPlateList::init_bed_type_info` (`PartPlate.cpp:8895-9058`), single-nozzle geometry. */
const BED_PARTS: Record<string, { left: PartSpec; bottom: PartSpec }> = {
  "Cool Plate": {
    left: [10, 130, 10, 110, "bbl_bed_pc_left.svg"],
    bottom: [74, -10, 148, 12, "bbl_bed_pc_bottom.svg"],
  },
  "Engineering Plate": {
    left: [7.5, 90, 12.5, 150, "bbl_bed_ep_left.svg"],
    bottom: [74, -10, 148, 12, "bbl_bed_ep_bottom.svg"],
  },
  "High Temp Plate": {
    left: [7.5, 50, 12.5, 190, "bbl_bed_pei_left.svg"],
    bottom: [74, -10, 148, 12, "bbl_bed_pei_bottom.svg"],
  },
  "Textured PEI Plate": {
    left: [10, 80, 10, 160, "bbl_bed_pte_left.svg"],
    bottom: [74, -10, 148, 12, "bbl_bed_pte_bottom.svg"],
  },
  "Textured Cool Plate": {
    left: [10, 130, 10, 110, "orca_bed_pct_left.svg"],
    bottom: [74, -10, 148, 12, "bbl_bed_pc_bottom.svg"],
  },
  "Supertack Plate": {
    left: [9, 70, 12.5, 170, "bbl_bed_st_left.svg"],
    bottom: [74, -10, 148, 12, "bbl_bed_st_bottom.svg"],
  },
};
const CALI: PartSpec = [18, 2, 224, 16, "bbl_cali_lines.svg"];

/** Loads the selected printer's plate logo or BBL bed-type/cali textures on demand. */
export function useBedTexture(): BedTextureAsset | null {
  const selection = useApp((state) => state.presetSelection);
  const scene = useApp((state) => state.scene);
  const printerDraft = useApp((state) => state.printerDraft);
  const printer = selection?.printer ?? String(scene?.settings?.printer?.printer_settings_id ?? "");
  const bedType = selection?.bedType ?? (scene?.settings?.project?.curr_bed_type as string | undefined) ?? "Cool Plate";
  const nozzles = scene?.settings?.printer?.nozzle_diameter;
  const nozzleCount = Array.isArray(nozzles)
    ? nozzles.length
    : typeof nozzles === "string"
      ? nozzles.split(",").length
      : 1;
  const [asset, setAsset] = useState<BedTextureAsset | null>(null);

  useEffect(() => {
    let stale = false;
    void (async () => {
      const loaded: THREE.Texture[] = [];
      if (!printer) {
        if (!stale) setAsset(null);
        return;
      }
      try {
        const catalog = await presetCatalog();
        const edits = await overrideTokens(printerDraft);
        const assets = await catalog.bedAssets(printer, edits);
        if (assets.bedTypeLogo) {
          const parts: BedTexturePart[] = [];
          const shape = bedFromSettings(useApp.getState().scene?.settings ?? null);
          const xs = shape.polygon.map(([x]) => x);
          const ys = shape.polygon.map(([, y]) => y);
          const xRate = (Math.max(...xs) - Math.min(...xs)) / 256;
          const yRate = (Math.max(...ys) - Math.min(...ys)) / 256;
          const specs: PartSpec[] = [];
          const spec = BED_PARTS[bedType];
          if (spec) specs.push(spec.left, spec.bottom);
          if (assets.caliLines) specs.push(CALI);
          for (const [x, y, w, h, file] of specs) {
            let bytes: Uint8Array | undefined;
            try {
              bytes = await loadBedTypeAsset(file);
            } catch {
              continue;
            }
            const texture = await loadBedTexture(bytes, file);
            if (!texture) continue;
            loaded.push(texture);
            parts.push({ texture, x: x * xRate, y: y * yRate, w: w * xRate, h: h * yRate });
          }
          if (stale) {
            for (const texture of loaded) texture.dispose();
            return;
          }
          setAsset(
            parts.length
              ? {
                  key: `${printer}:${bedType}:${assets.caliLines}:${nozzleCount}:${JSON.stringify(edits)}`,
                  kind: "bedtype",
                  parts,
                }
              : null,
          );
          return;
        }
        const logo = assets.texture;
        if (!logo) {
          if (!stale) setAsset(null);
          return;
        }
        const bytes =
          logo.kind === "vendor" ? await loadVendorAsset(logo.vendor, logo.file) : await loadBedFile(logo.value);
        const file = logo.kind === "vendor" ? logo.file : logo.value;
        const texture = bytes ? await loadBedTexture(bytes, file) : null;
        if (texture) loaded.push(texture);
        if (stale) {
          for (const item of loaded) item.dispose();
          return;
        }
        setAsset(texture ? { key: `${printer}:logo:${file}`, kind: "logo", texture } : null);
      } catch {
        for (const texture of loaded) texture.dispose();
        if (!stale) setAsset(null);
      }
    })();
    return () => {
      stale = true;
    };
  }, [printer, printerDraft, bedType, nozzleCount]);

  return asset;
}
