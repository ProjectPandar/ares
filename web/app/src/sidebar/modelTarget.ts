import type {
  ConfigOptionDef,
  ConfigValue,
  OptionMap,
  OptionScopes,
  OptionValue,
  PlaterLayout,
  Scene,
  SceneObject,
} from "@ares-slicer/wasm";
import { useEffect, useMemo, useState } from "react";
import { applyLayout } from "../state/plates";
import { slicer } from "../state/slicer";
import type { FilamentSelection } from "../state/filamentAssignment";
import { useApp } from "../state/store";
import { decodeOptions } from "../state/typedSettings";
import { discardSnapshot, takeSnapshot } from "../state/undoRedo";
import type { RuleChangeWriter } from "./fieldRules";
import type { LayoutPage, LayoutRow } from "./layoutTypes";
import { PROCESS_PAGES } from "./processLayout";

export type ModelTargetKind = "object" | "part" | "heightRange";

type TargetSpec =
  | { kind: "object"; objectId: number }
  | { kind: "part"; objectId: number; volumeId: number }
  | { kind: "heightRange"; objectId: number; min: number; max: number };

export type ModelTarget = TargetSpec & {
  inherited: OptionMap;
  options: Record<string, OptionValue>;
  rawOptions: Record<string, string>;
  keys: ReadonlySet<string>;
};

export function targetSpec(
  scene: Scene | null,
  selection: readonly FilamentSelection[],
  range: ReturnType<typeof useApp.getState>["layerRangeSelection"],
): TargetSpec | null {
  if (range) {
    if (range.kind !== "range") return null;
    return {
      kind: "heightRange",
      objectId: range.object,
      min: range.min,
      max: range.max,
    };
  }
  if (selection.length !== 1) return null;
  const target = selection[0];
  if (target.instance !== undefined && target.volume === undefined) return null;
  if (!scene?.objects.some((object) => object.id === target.object)) return null;
  if (target.volume !== undefined) return { kind: "part", objectId: target.object, volumeId: target.volume };
  return { kind: "object", objectId: target.object };
}

export function useTargetObject(): SceneObject | undefined {
  const scene = useApp((state) => state.scene);
  const selection = useApp((state) => state.filamentSelection);
  const range = useApp((state) => state.layerRangeSelection);
  const spec = targetSpec(scene, selection, range);
  return spec ? scene?.objects.find((object) => object.id === spec.objectId) : undefined;
}

const decodedCache = new Map<string, OptionMap>();
const EMPTY_OPTIONS: OptionMap = {};
const EMPTY_STRING_MAP: Record<string, string> = {};

async function seedDecoded(raw: Record<string, string>, defs: ReadonlyMap<string, ConfigOptionDef>) {
  if (Object.keys(raw).length === 0) return {};
  const key = JSON.stringify(raw);
  const existing = decodedCache.get(key);
  if (existing) return existing;
  const values = { ...raw, ...(await decodeOptions(defs, raw)) };
  decodedCache.set(key, values);
  return values;
}

function useDecodedOptions(raw: Record<string, string>, defs: ReadonlyMap<string, ConfigOptionDef>): OptionMap | null {
  const key = JSON.stringify(raw);
  const [decoded, setDecoded] = useState<{
    raw: Record<string, string>;
    values: OptionMap;
  } | null>(null);
  useEffect(() => {
    if (Object.keys(raw).length === 0 || defs.size === 0 || decodedCache.has(key)) return;
    let stale = false;
    void seedDecoded(raw, defs).then((values) => {
      if (!stale) setDecoded({ raw, values });
    });
    return () => {
      stale = true;
    };
  }, [key, raw, defs]);
  if (Object.keys(raw).length === 0) return EMPTY_OPTIONS;
  if (defs.size === 0) return raw;
  const cached = decodedCache.get(key);
  if (cached) return cached;
  return decoded?.raw === raw ? decoded.values : null;
}

/** Merges an object's overrides over its inherited config; nullable vectors merge slot by slot. */
function mergeInherited(base: OptionMap, object: OptionMap, defs: ReadonlyMap<string, ConfigOptionDef>): OptionMap {
  const merged: OptionMap = { ...base };
  for (const [key, value] of Object.entries(object)) {
    const inherited = base[key];
    const def = defs.get(key);
    if (Array.isArray(value) && Array.isArray(inherited) && def?.type.endsWith("_nullable")) {
      const length = Math.max(value.length, inherited.length);
      merged[key] = Array.from({ length }, (_, index) => {
        const slot = value[index];
        return slot === null || slot === undefined ? inherited[index] : slot;
      });
    } else {
      merged[key] = value;
    }
  }
  return merged;
}

export function useModelTarget(globalValues: OptionMap | null): ModelTarget | null {
  const scene = useApp((state) => state.scene);
  const selection = useApp((state) => state.filamentSelection);
  const range = useApp((state) => state.layerRangeSelection);
  const scopes = useApp((state) => state.optionScopes);
  const defs = useApp((state) => state.configDefs);
  const spec = useMemo(() => targetSpec(scene, selection, range), [scene, selection, range]);
  const object = spec ? scene?.objects.find((item) => item.id === spec.objectId) : undefined;
  const objectRaw = object?.options ?? EMPTY_STRING_MAP;
  const objectOptions = useDecodedOptions(objectRaw, defs);
  const plateRaw = scene?.plateRuleValues ?? EMPTY_STRING_MAP;
  const plateOptions = useDecodedOptions(plateRaw, defs);
  const volume = spec?.kind === "part" ? object?.volumes.find((item) => item.id === spec.volumeId) : undefined;
  const layerRange =
    spec?.kind === "heightRange"
      ? object?.layerConfigRanges?.find((item) => item.minZ === spec.min && item.maxZ === spec.max)
      : undefined;
  const targetRaw =
    spec?.kind === "object"
      ? objectRaw
      : spec?.kind === "part"
        ? (volume?.options ?? EMPTY_STRING_MAP)
        : spec?.kind === "heightRange"
          ? (layerRange?.options ?? EMPTY_STRING_MAP)
          : EMPTY_STRING_MAP;
  const targetOptions = useDecodedOptions(targetRaw, defs);
  const keySet = useMemo(() => {
    if (!scopes || !spec) return new Set<string>();
    const list: (keyof OptionScopes)[] = spec.kind === "heightRange" ? ["heightRange"] : [spec.kind];
    return new Set(list.flatMap((name) => scopes[name]));
  }, [scopes, spec]);
  const base = useMemo(() => {
    if (plateOptions === null) return null;
    return { ...(globalValues ?? EMPTY_OPTIONS), ...plateOptions };
  }, [globalValues, plateOptions]);
  const inherited = useMemo(() => {
    if (!base) return null;
    if (!objectOptions) return null;
    if (spec?.kind === "object") return base;
    return mergeInherited(base, objectOptions, defs);
  }, [base, objectOptions, defs, spec?.kind]);
  return useMemo(() => {
    if (!spec || !object || targetOptions === null || inherited === null) return null;
    if (spec.kind === "part" && (!volume || objectOptions === null)) return null;
    if (spec.kind === "heightRange" && (!layerRange || objectOptions === null)) return null;
    return {
      ...spec,
      inherited,
      options: targetOptions as Record<string, OptionValue>,
      rawOptions: targetRaw,
      keys: keySet,
    };
  }, [spec, object, volume, layerRange, targetOptions, inherited, targetRaw, keySet, objectOptions]);
}

function filterRow(row: LayoutRow, keys: ReadonlySet<string>): LayoutRow | null {
  if (row.kind === "separator") return row;
  if (row.kind === "line") {
    const options = row.options.filter((option) => keys.has(option.key));
    return options.length ? { ...row, options } : null;
  }
  return keys.has(row.key) ? row : null;
}

function buildPages(
  kind: ModelTargetKind,
  keys: ReadonlySet<string>,
  frequent: Record<ModelTargetKind, readonly string[]>,
): LayoutPage[] {
  const out: LayoutPage[] = [];
  const freqRows: LayoutRow[] = frequent[kind].filter((key) => keys.has(key)).map((key) => ({ kind: "option", key }));
  if (freqRows.length) out.push({ title: "Frequent", groups: [{ title: "", rows: freqRows }] });
  for (const page of PROCESS_PAGES) {
    const groups = page.groups
      .map((group) => ({
        ...group,
        rows: group.rows.map((row) => filterRow(row, keys)).filter((row): row is LayoutRow => row !== null),
      }))
      .filter((group) => group.rows.some((row) => row.kind !== "separator"));
    if (groups.length) out.push({ ...page, groups });
  }
  return out;
}

export const modelPages = (kind: ModelTargetKind, keys: ReadonlySet<string>) =>
  buildPages(kind, keys, {
    object: ["layer_height", "sparse_infill_density", "wall_loops", "enable_support"],
    part: ["sparse_infill_density", "wall_loops"],
    heightRange: ["layer_height", "sparse_infill_density", "wall_loops"],
  });

function scalarType(type: string): string {
  const base = type.replace(/_nullable$/, "");
  const map: Record<string, string> = {
    bools: "bool",
    ints: "int",
    floats: "float",
    percents: "percent",
    enums: "enum",
    strings: "string",
    floats_or_percents: "float_or_percent",
    points: "point",
  };
  return map[base] ?? base;
}

function scalarValue(type: string, value: unknown): unknown {
  if (value === null || value === undefined) return value;
  if (type === "bool") return typeof value === "boolean" ? value : value === "1" || value === "true";
  if (type === "int" || type === "float")
    return typeof value === "number" ? value : Number(String(value).replace(/%$/, ""));
  if (type === "percent") return typeof value === "number" ? value : Number(String(value).replace(/%$/, ""));
  if (type === "float_or_percent") {
    if (typeof value === "object" && !Array.isArray(value) && "value" in value) return value;
    const text = String(value);
    return {
      value: Number(text.replace(/%$/, "")),
      percent: text.endsWith("%"),
    };
  }
  if (type === "enum" || type === "string") return typeof value === "string" ? value : String(value);
  if (type === "point") return Array.isArray(value) ? value.map((item) => Number(item)) : value;
  if (type === "points" || type === "points_groups") return value;
  return value;
}

function typedValue(def: ConfigOptionDef | undefined, value: unknown): unknown {
  if (!def) return value;
  if (Array.isArray(value)) {
    const element = scalarType(def.type);
    if (element === "point") return value.map((item) => scalarValue("point", item));
    return value.map((item) => scalarValue(element, item));
  }
  return scalarValue(def.type, value);
}

export async function encodeModelValue(
  key: string,
  value: unknown,
  defs: ReadonlyMap<string, ConfigOptionDef>,
): Promise<string | undefined> {
  if (value === undefined) return undefined;
  if (typeof value === "string") return value;
  const def = defs.get(key);
  const [encoded] = await slicer.encodeConfigValues([[key, typedValue(def, value) as ConfigValue]]);
  return encoded;
}

function layoutOptions(layout: PlaterLayout, target: ModelTarget): Record<string, string> {
  const object = layout.objects.find((item) => item.id === target.objectId);
  if (!object) return {};
  if (target.kind === "object") return object.options ?? {};
  if (target.kind === "part") return object.volumes.find((item) => item.id === target.volumeId)?.options ?? {};
  return object.layerConfigRanges?.find((item) => item.minZ === target.min && item.maxZ === target.max)?.options ?? {};
}

export async function writeTargetEdits(target: ModelTarget, edits: { key: string; value: unknown }[]) {
  const state = useApp.getState();
  if (!edits.length) return;
  let layout: PlaterLayout | undefined;
  for (const edit of edits) {
    if (!target.keys.has(edit.key)) continue;
    const { plater, scene } = useApp.getState();
    const object = scene?.objects.findIndex((item) => item.id === target.objectId) ?? -1;
    if (!plater || object < 0) return;
    const token = await encodeModelValue(edit.key, edit.value, useApp.getState().configDefs);
    if (target.kind === "object") {
      layout = await plater.setObjectOption(object, edit.key, token);
    } else if (target.kind === "part") {
      const volume = scene!.objects[object].volumes.findIndex((item) => item.id === target.volumeId);
      if (volume < 0) return;
      layout = await plater.setVolumeOption(object, volume, edit.key, token);
    } else {
      layout = await plater.setLayerRangeOption(object, target.min, target.max, edit.key, token);
    }
    if (useApp.getState().plater !== plater) return;
  }
  if (layout) {
    await seedDecoded(layoutOptions(layout, target), useApp.getState().configDefs);
    applyLayout(layout, state.currentPlate);
  }
}

export function targetRuleWriter(target: ModelTarget): RuleChangeWriter {
  return (edits) =>
    writeTargetEdits(
      target,
      edits.map(({ key, value }) => ({ key, value })),
    );
}

export function targetEditWriter(target: ModelTarget, key: string): RuleChangeWriter {
  return async (edits) => {
    const state = useApp.getState();
    takeSnapshot(`Change Option ${key}`);
    try {
      await writeTargetEdits(
        target,
        edits.map((edit) => ({ key: edit.key, value: edit.value })),
      );
    } catch (error) {
      if (useApp.getState().plater === state.plater) await discardSnapshot();
      throw error;
    }
  };
}

export async function resetModelTarget(target: ModelTarget) {
  const state = useApp.getState();
  const { plater, scene } = state;
  const object = scene?.objects.findIndex((item) => item.id === target.objectId) ?? -1;
  if (!plater || object < 0) return;
  const volume =
    target.kind === "part" ? scene!.objects[object].volumes.findIndex((item) => item.id === target.volumeId) : -1;
  if (target.kind === "part" && volume < 0) return;
  takeSnapshot("Reset Options");
  try {
    const layout =
      target.kind === "object"
        ? await plater.resetObjectOptions(object)
        : target.kind === "part"
          ? await plater.resetVolumeOptions(object, volume)
          : await plater.resetLayerRangeOptions(object, target.min, target.max);
    if (useApp.getState().plater === plater) applyLayout(layout, state.currentPlate);
  } catch (error) {
    if (useApp.getState().plater === plater) await discardSnapshot();
    throw error;
  }
}
