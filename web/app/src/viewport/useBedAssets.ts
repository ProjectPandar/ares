import { useEffect, useRef, useState } from "react";
import { loadBedTypeAsset, loadVendorAsset } from "@ares-slicer/profiles";
import type { BedAssets } from "@ares-slicer/wasm";
import { loadBedFile } from "../state/bedFiles";
import { presetCatalog } from "../state/presetCatalog";
import { overrideTokens } from "../state/presetSlice";
import { useApp } from "../state/store";
import { parseBedModel, type BedModelAsset } from "./bedModel";
import { loadBedTexture, type BedTextureAsset, type BedTexturePart } from "./bedTexture";

const CALI = { x: 18, y: 2, w: 224, h: 16, file: "bbl_cali_lines.svg" };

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
        const assets = await catalog.bedAssets(printer, edits, bedType);
        const key = JSON.stringify([assets.model, assets.texture, assets.bedTypeLogo, assets.caliLines, assets.parts]);
        if (!stale) setAnswer((previous) => (previous?.key === key ? previous : { key, assets }));
      } catch {
        if (!stale) setAnswer(null);
      }
    })();
    return () => {
      stale = true;
    };
  }, [printer, printerDraft, bedType]);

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
        const specs = [...assets.parts];
        if (assets.caliLines) specs.push(CALI);
        nextTextureKey = `bedtype:${bedType}:${assets.caliLines}:${specs.map((part) => `${part.x},${part.y},${part.w},${part.h},${part.file}`).join(";")}`;
        if (nextTextureKey !== textureRef.current.key) {
          const parts: BedTexturePart[] = [];
          for (const part of specs) {
            const data = await loadBytes(bytes.current, `image:${part.file}`, () => loadBedTypeAsset(part.file));
            const item = data ? await loadBedTexture(data, part.file) : null;
            if (item) parts.push({ texture: item, x: part.x, y: part.y, w: part.w, h: part.h });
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
  }, [answer, bedType]);

  return { model, texture };
}
