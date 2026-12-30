import { useEffect, useRef, useState } from "react";
import { loadBedTypeAsset, loadVendorAsset } from "@ares-slicer/profiles";
import type { BedAssets } from "@ares-slicer/wasm";
import { loadBedFile } from "../state/bedFiles";
import { presetCatalog } from "../state/presetCatalog";
import { overrideTokens } from "../state/presetSlice";
import { useApp } from "../state/store";
import { parseBedModel, type BedModelAsset } from "./bedModel";
import { bedFromSettings } from "./bedShape";
import { loadBedTexture, type BedTextureAsset, type BedTexturePart } from "./bedTexture";

type PartSpec = [x: number, y: number, w: number, h: number, file: string];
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
/** `init_bed_type_info` (`PartPlate.cpp:8963-8999`): two-nozzle middle + left-bottom parts. */
const BED_PARTS_DOUBLE: Record<string, { first: PartSpec; second: PartSpec }> = {
  "Cool Plate": {
    first: [57, 300, 236.12, 10, "bbl_bed_pc_middle.svg"],
    second: [45, -14.5, 70, 8, "bbl_bed_pc_left_bottom.svg"],
  },
  "Engineering Plate": {
    first: [57, 300, 236.12, 10, "bbl_bed_ep_middle.svg"],
    second: [45, -14.5, 260, 8, "bbl_bed_ep_left_bottom.svg"],
  },
  "High Temp Plate": {
    first: [57, 300, 236.12, 10, "bbl_bed_pei_middle.svg"],
    second: [45, -14.5, 70, 8, "bbl_bed_pei_left_bottom.svg"],
  },
  "Textured PEI Plate": {
    first: [57, 300, 236.12, 10, "bbl_bed_pte_middle.svg"],
    second: [45, -14.5, 70, 8, "bbl_bed_pte_left_bottom.svg"],
  },
  "Textured Cool Plate": {
    first: [10, 130, 10, 110, "orca_bed_pct_left.svg"],
    second: [45, -14.5, 70, 8, "bbl_bed_pc_left_bottom.svg"],
  },
  "Supertack Plate": {
    first: [57, 300, 236.12, 10, "bbl_bed_st_middle.svg"],
    second: [45, -14.5, 260, 8, "bbl_bed_st_left_bottom.svg"],
  },
};

function fileKey(file: { kind: "vendor"; vendor: string; file: string } | { kind: "custom"; value: string }) {
  return file.kind === "vendor" ? `vendor:${file.vendor}/${file.file}` : `custom:${file.value}`;
}

function loadBytes(
  cache: Map<string, Promise<Uint8Array | undefined>>,
  key: string,
  loader: () => Promise<Uint8Array | undefined>,
) {
  let pending = cache.get(key);
  if (!pending) {
    pending = loader().catch(() => undefined);
    cache.set(key, pending);
  }
  return pending;
}

/** One `bedAssets` question per printer/draft; model and texture files load only when their key changes. */
export function useBedAssets(): { model: BedModelAsset | null; texture: BedTextureAsset | null } {
  const selection = useApp((state) => state.presetSelection);
  const scene = useApp((state) => state.scene);
  const settings = scene?.settings ?? null;
  const currentPlate = useApp((state) => state.currentPlate);
  const printerDraft = useApp((state) => state.printerDraft);
  const printer = selection?.printer ?? String(settings?.printer?.printer_settings_id ?? "");
  const plate = scene?.plates[currentPlate];
  const bedType =
    plate?.bedType && plate.bedType !== "Default Plate"
      ? plate.bedType
      : (selection?.bedType ?? (settings?.project?.curr_bed_type as string | undefined) ?? "Cool Plate");
  const nozzles = settings?.printer?.nozzle_diameter;
  const nozzleCount = Array.isArray(nozzles)
    ? nozzles.length
    : typeof nozzles === "string"
      ? nozzles.split(",").length
      : 1;
  const [answer, setAnswer] = useState<{ key: string; assets: BedAssets } | null>(null);
  const [model, setModel] = useState<BedModelAsset | null>(null);
  const [texture, setTexture] = useState<BedTextureAsset | null>(null);
  const modelRef = useRef<{ key: string; asset: BedModelAsset | null }>({ key: "", asset: null });
  const textureRef = useRef<{ key: string; asset: BedTextureAsset | null }>({ key: "", asset: null });
  const bytes = useRef(new Map<string, Promise<Uint8Array | undefined>>());

  useEffect(() => {
    let stale = false;
    void (async () => {
      if (!printer) {
        if (!stale) setAnswer(null);
        return;
      }
      try {
        const catalog = await presetCatalog();
        const edits = await overrideTokens(printerDraft);
        const assets = await catalog.bedAssets(printer, edits);
        const key = JSON.stringify([assets.model, assets.texture, assets.bedTypeLogo, assets.caliLines]);
        if (!stale) setAnswer((previous) => (previous?.key === key ? previous : { key, assets }));
      } catch {
        if (!stale) setAnswer(null);
      }
    })();
    return () => {
      stale = true;
    };
  }, [printer, printerDraft]);

  useEffect(() => {
    let stale = false;
    void (async () => {
      if (!answer) {
        modelRef.current = { key: "", asset: null };
        textureRef.current = { key: "", asset: null };
        if (!stale) {
          setModel(null);
          setTexture(null);
        }
        return;
      }
      const assets = answer.assets;
      const modelKey = assets.model ? fileKey(assets.model) : "";
      if (modelKey !== modelRef.current.key) {
        modelRef.current = { key: modelKey, asset: null };
        let parsed: BedModelAsset | null = null;
        if (assets.model) {
          const file = assets.model;
          const data =
            file.kind === "vendor"
              ? await loadBytes(bytes.current, modelKey, () => loadVendorAsset(file.vendor, file.file))
              : await loadBytes(bytes.current, modelKey, () => loadBedFile(file.value));
          if (data) parsed = parseBedModel(data, file.kind === "vendor" ? file.file : file.value, modelKey);
        }
        if (stale) {
          parsed?.geometry.dispose();
          return;
        }
        modelRef.current = { key: modelKey, asset: parsed };
        setModel(parsed);
      }
      let nextTextureKey = "";
      if (assets.bedTypeLogo) {
        const specs: PartSpec[] = [];
        const double = nozzleCount > 1;
        const spec = BED_PARTS[bedType];
        const doubleSpec = BED_PARTS_DOUBLE[bedType];
        if (double && doubleSpec) specs.push(doubleSpec.first, doubleSpec.second);
        else if (!double && spec) specs.push(spec.left, spec.bottom);
        if (assets.caliLines) specs.push(CALI);
        nextTextureKey = `bedtype:${bedType}:${assets.caliLines}:${nozzleCount}:${specs.map((part) => part[4]).join(",")}`;
        if (nextTextureKey !== textureRef.current.key) {
          const shape = bedFromSettings(settings);
          const xs = shape.polygon.map(([x]) => x);
          const ys = shape.polygon.map(([, y]) => y);
          const xRate = double ? 1 : (Math.max(...xs) - Math.min(...xs)) / 256;
          const yRate = double ? 1 : (Math.max(...ys) - Math.min(...ys)) / 256;
          const parts: BedTexturePart[] = [];
          for (const [x, y, w, h, file] of specs) {
            const data = await loadBytes(bytes.current, `image:${file}`, () => loadBedTypeAsset(file));
            const item = data ? await loadBedTexture(data, file) : null;
            if (item) parts.push({ texture: item, x: x * xRate, y: y * yRate, w: w * xRate, h: h * yRate });
          }
          if (stale) {
            for (const part of parts) part.texture.dispose();
            return;
          }
          const asset: BedTextureAsset | null = parts.length ? { key: nextTextureKey, kind: "bedtype", parts } : null;
          textureRef.current = { key: nextTextureKey, asset };
          setTexture(asset);
        }
      } else {
        const logo = assets.texture;
        nextTextureKey = logo ? `logo:${fileKey(logo)}` : "";
        if (nextTextureKey !== textureRef.current.key) {
          let item = null;
          if (logo) {
            const data =
              logo.kind === "vendor"
                ? await loadBytes(bytes.current, nextTextureKey, () => loadVendorAsset(logo.vendor, logo.file))
                : await loadBytes(bytes.current, nextTextureKey, () => loadBedFile(logo.value));
            item = data ? await loadBedTexture(data, logo.kind === "vendor" ? logo.file : logo.value) : null;
          }
          if (stale) {
            item?.dispose();
            return;
          }
          const asset: BedTextureAsset | null = item ? { key: nextTextureKey, kind: "logo", texture: item } : null;
          textureRef.current = { key: nextTextureKey, asset };
          setTexture(asset);
        }
      }
    })();
    return () => {
      stale = true;
    };
  }, [answer, bedType, nozzleCount, settings]);

  return { model, texture };
}
