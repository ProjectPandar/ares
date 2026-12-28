import type { FilamentSlots, Scene } from "@ares-slicer/wasm";
import { useMemo } from "react";
import { activeFilamentNames } from "../state/filamentAssignment";
import { slotColours, type SlotColours } from "../state/filamentColours";
import { type CompatibleState, type PresetSelection, useApp } from "../state/store";
import type { FilamentSlotChoice } from "./dynamicFilamentList";
import { stringList } from "./options";

export type FilamentSlotDescriptor = FilamentSlotChoice & { swatch?: SlotColours };

function mixedFlags(slots: FilamentSlots | undefined, settings: Scene["settings"]): boolean[] {
  if (slots?.slots.length) return slots.slots.map(({ isMixed }) => isMixed);
  return stringList(settings?.filament ?? settings?.project, "filament_is_mixed").map(
    (value) => value === "1" || value.toLowerCase() === "true",
  );
}

/** The active filament slots: names, types, mixed flags and colour picker values. */
export function filamentSlotDescriptors(
  scene: Scene | null,
  selection: PresetSelection | null,
  compatible: CompatibleState | null,
): FilamentSlotDescriptor[] {
  const settings = scene?.settings ?? null;
  const names = activeFilamentNames(selection, scene);
  const swatches = slotColours(selection, settings, scene?.filamentSlots);
  const types = stringList(scene?.filamentSettings ?? settings?.filament, "filament_type");
  const mixed = mixedFlags(scene?.filamentSlots, settings);
  const count = Math.max(names.length, swatches.length, types.length, mixed.length);
  const info = compatible?.status === "done" ? compatible.filamentInfo : null;
  return Array.from({ length: count }, (_, index) => {
    const name = names[index] ?? "";
    const selectedType = selection ? info?.get(name)?.type : undefined;
    return {
      slot: index + 1,
      type: selectedType || types[index] || "",
      mixed: mixed[index] ?? false,
      swatch: swatches[index],
    };
  });
}

export function useFilamentSlotDescriptors(): FilamentSlotDescriptor[] {
  const scene = useApp((state) => state.scene);
  const selection = useApp((state) => state.presetSelection);
  const compatible = useApp((state) => state.compatible);
  return useMemo(() => filamentSlotDescriptors(scene, selection, compatible), [scene, selection, compatible]);
}
