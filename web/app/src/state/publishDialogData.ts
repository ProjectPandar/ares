import type { OptionMap, PublishKeyLists } from "@ares-slicer/wasm";
import { publishPageModel, type PublishExtruder, type PublishPageModel } from "../sidebar/publishModel";
import { filamentNames } from "../sidebar/options";
import { tabValues } from "./typedSettings";
import { presetCatalog } from "./presetCatalog";
import { presetValues } from "./presetSlice";
import { slicer } from "./slicer";
import { useApp } from "./store";

export interface PublishDialogData {
  model: PublishPageModel;
  keys: PublishKeyLists;
  values: OptionMap;
  settingIds: string[];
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
  const aliases = await Promise.all(
    names.map(async (name) => {
      try {
        return (await catalog.presetInfo("filament", name)).alias;
      } catch {
        return "";
      }
    }),
  );
  const filamentTitles = Object.fromEntries(aliases.map((alias, slot) => [slot, alias]).filter(([, alias]) => alias));
  const slotViews = scene.filamentSlots?.slots ?? [];
  if (slotViews.length > 0) {
    values = {
      ...values,
      filament_is_mixed: slotViews.map((slot) => (slot.isMixed ? "1" : "0")),
      filament_colour: slotViews.map((slot) => slot.colour),
      filament_settings_id: slotViews.map((slot) => slot.preset),
      filament_mixed_gradient: slotViews.map((slot) => (slot.mixedGradient ? "1" : "0")),
      filament_mixed_components: slotViews.map((slot) => slot.components.join(",")),
      filament_mixed_sublayer_ratios: slotViews.map((slot) =>
        slot.percentages.map((percent) => (percent / 100).toFixed(4)).join(","),
      ),
    };
  }
  const projectFilament = { ...scene.settings?.project, ...scene.settings?.filament };
  for (const key of [
    "filament_mixed_gradient",
    "filament_mixed_gradient_range",
    "filament_mixed_gradient_curve",
    "filament_mixed_gradient_per_part",
  ])
    if (projectFilament[key] !== undefined) values[key] = projectFilament[key];
  values = { ...values, ...overrides, ...processDraft };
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
  return { model, keys, values, settingIds };
}

export { mixedComponents, normalizeFilamentType, rawSlot, slotColour } from "./publishDialogValues";
