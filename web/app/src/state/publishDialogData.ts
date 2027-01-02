import type { GradientPreview, OptionMap, PublishKeyLists } from "@ares-slicer/wasm";
import { publishPageModel, type PublishExtruder, type PublishPageModel } from "../sidebar/publishModel";
import { filamentNames } from "../sidebar/options";
import { tabValues } from "./typedSettings";
import { presetCatalog } from "./presetCatalog";
import { presetValues } from "./presetSlice";
import { slicer } from "./slicer";
import { useApp } from "./store";
import { applySlotViews } from "./publishDialogValues";

export interface PublishDialogData {
  model: PublishPageModel;
  keys: PublishKeyLists;
  values: OptionMap;
  settingIds: string[];
  gradientPreviews: Record<number, GradientPreview>;
  gradientRamps: Record<number, string[]>;
}

function extruders(): PublishExtruder[] {
  const panel = useApp.getState().printerPanel;
  const count = Math.max(1, panel?.nozzleDiameters.length ?? 1);
  return Array.from({ length: count }, (_, index) => ({
    title:
      count === 1
        ? "Extruder"
        : panel?.bbl
          ? index === 0
            ? "Left Extruder"
            : index === 1
              ? "Right Extruder"
              : `Extruder ${index + 1}`
          : `Extruder ${index + 1}`,
    variant: index,
  }));
}

/** The Publish dialog's rows and the settings identities its OK builds material entries from. */
export async function loadPublishDialogData(): Promise<PublishDialogData | null> {
  const { file, scene, presetSelection, typedSettings, processDraft, printerDraft, filamentDrafts, overrides } =
    useApp.getState();
  const { plater } = useApp.getState();
  if (!plater || !scene) return null;
  const keys = await slicer.publishKeyLists();
  let values: OptionMap;
  if (presetSelection && file) {
    values = await presetValues(file, scene, presetSelection);
  } else if (scene.settings && typedSettings) {
    values = {
      ...tabValues(scene.settings, typedSettings, "printer"),
      ...tabValues(scene.settings, typedSettings, "filament"),
      ...tabValues(scene.settings, typedSettings, "process"),
    };
  } else {
    values = {};
  }
  const usedSlots = await plater.publishUsedFilamentSlots();
  const names = presetSelection?.filaments ?? filamentNames(scene.settings);
  const catalog = await presetCatalog();
  const settingIds = names.length > 0 ? await catalog.publishSettingIds(names) : [];
  const filamentTitles = Object.fromEntries(
    await Promise.all(
      names.map(async (name, slot) => {
        let alias = "";
        try {
          alias = (await catalog.presetInfo("filament", name)).alias;
        } catch {}
        return [slot, alias || name] as const;
      }),
    ),
  );
  const slotViews = scene.filamentSlots?.slots ?? [];
  values = applySlotViews(values, slotViews);
  values = { ...values, ...overrides, ...processDraft };
  const gradientPreviews: Record<number, GradientPreview> = {};
  const gradientRamps: Record<number, string[]> = {};
  for (const [slot, view] of slotViews.entries()) {
    gradientRamps[slot] = view.gradientRamp;
    if (view.isMixed && view.mixedGradient)
      gradientPreviews[slot] = await slicer.mixedGradientPreview(view.mixedGradientRange, view.mixedGradientCurve);
  }
  const dirtyKeys = [
    ...Object.keys(overrides),
    ...Object.keys(processDraft),
    ...Object.keys(printerDraft),
    ...Object.values(filamentDrafts).flatMap((draft) => Object.keys(draft)),
  ];
  const extruderList = extruders();
  const model = publishPageModel({
    defs: useApp.getState().configDefs,
    keys,
    printer: values,
    filament: values,
    process: values,
    dirtyKeys,
    usedSlots,
    filamentTitles,
    printerExtruders: extruderList,
    processExtruders: extruderList,
  });
  return { model, keys, values, settingIds, gradientPreviews, gradientRamps };
}

export { mixedComponents, normalizeFilamentType, rawSlot, slotColour } from "./publishDialogValues";
