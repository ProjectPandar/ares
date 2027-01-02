import type { FilamentSlots, Scene } from "@ares-slicer/wasm";
import { useEffect, useMemo, useState } from "react";
import { activeFilamentNames } from "../state/filamentAssignment";
import { slotColours, type SlotColours } from "../state/filamentColours";
import { slicer } from "../state/slicer";
import { type CompatibleState, type PresetSelection, useApp } from "../state/store";
import type { FilamentSlotChoice } from "./dynamicFilamentList";
import { stringList } from "./options";

export type FilamentSlotDescriptor = FilamentSlotChoice & {
  swatch?: SlotColours;
  isSupport: boolean;
  filamentId: string;
};

const displayCache = new Map<string, Promise<string[]>>();

function filamentDisplayTypes(key: string, config: Record<string, unknown>, count: number): Promise<string[]> {
  let pending = displayCache.get(key);
  if (!pending) {
    pending = Promise.all(Array.from({ length: count }, (_, slot) => slicer.filamentTypeDisplay(config, slot)));
    displayCache.set(key, pending);
    void pending.catch(() => displayCache.delete(key));
  }
  return pending;
}

function mixedFlags(slots: FilamentSlots | undefined, settings: Scene["settings"]): boolean[] {
  if (slots?.slots.length) return slots.slots.map(({ isMixed }) => isMixed);
  return stringList(settings?.filament ?? settings?.project, "filament_is_mixed").map(
    (value) => value === "1" || value.toLowerCase() === "true",
  );
}

function boolList(value: unknown): boolean[] {
  if (value === undefined || value === null) return [];
  const values = Array.isArray(value) ? value : [value];
  return values.map((item) => {
    if (typeof item === "boolean") return item;
    if (typeof item === "number") return item !== 0;
    return item === "1" || String(item).toLowerCase() === "true";
  });
}

/** The active filament slots: names, displayed types, mixed flags and colour picker values. */
export function filamentSlotDescriptors(
  scene: Scene | null,
  selection: PresetSelection | null,
  compatible: CompatibleState | null,
): FilamentSlotDescriptor[] {
  const settings = scene?.settings ?? null;
  const filamentSettings = scene?.filamentSettings ?? settings?.filament;
  const names = activeFilamentNames(selection, scene);
  const swatches = slotColours(selection, settings, scene?.filamentSlots);
  const types = stringList(filamentSettings, "filament_type");
  const mixed = mixedFlags(scene?.filamentSlots, settings);
  const supportFlags = boolList(filamentSettings?.filament_is_support);
  const projectIds = stringList(settings?.project, "filament_ids");
  const filamentIds = projectIds.length ? projectIds : stringList(filamentSettings, "filament_id");
  // `types` may be older than the slots: the settings of a loaded project stay when another printer brings fewer.
  const count = Math.max(names.length, swatches.length, mixed.length);
  const info = compatible?.status === "done" ? compatible.filamentInfo : null;
  return Array.from({ length: count }, (_, index) => {
    const name = names[index] ?? "";
    const preset = selection && info ? info.get(name) : undefined;
    return {
      slot: index + 1,
      type: preset?.type || types[index] || "",
      mixed: mixed[index] ?? false,
      swatch: swatches[index],
      isSupport: preset ? preset.isSupport : (supportFlags[index] ?? false),
      filamentId: filamentIds[index] ?? "",
    };
  });
}

export function useFilamentSlotDescriptors(): FilamentSlotDescriptor[] {
  const scene = useApp((state) => state.scene);
  const selection = useApp((state) => state.presetSelection);
  const compatible = useApp((state) => state.compatible);
  const descriptors = useMemo(
    () => filamentSlotDescriptors(scene, selection, compatible),
    [scene, selection, compatible],
  );
  const payload = useMemo(
    () => ({
      key: JSON.stringify(descriptors.map(({ type, isSupport, filamentId }) => [type, isSupport, filamentId])),
      config: {
        filament_type: descriptors.map(({ type }) => type),
        filament_is_support: descriptors.map(({ isSupport }) => isSupport),
        filament_id: descriptors.map(({ filamentId }) => filamentId),
      },
    }),
    [descriptors],
  );
  const [displayed, setDisplayed] = useState<{ key: string; values: string[] } | null>(null);
  useEffect(() => {
    if (descriptors.length === 0) return;
    let stale = false;
    void filamentDisplayTypes(payload.key, payload.config, descriptors.length).then(
      (values) => {
        if (!stale) setDisplayed({ key: payload.key, values });
      },
      () => {},
    );
    return () => {
      stale = true;
    };
  }, [descriptors, payload]);
  return useMemo(() => {
    if (displayed?.key !== payload.key) return descriptors;
    return descriptors.map((descriptor, index) => ({
      ...descriptor,
      type: displayed.values[index] || descriptor.type,
    }));
  }, [descriptors, displayed, payload.key]);
}
