import type {
  OptionMap,
  OptionValue,
  ProjectRuleFacts,
  RuleFacts,
  RuleFilamentPage,
  RuleFilamentSlotFacts,
} from "@ares-slicer/wasm";
import { saveConfig, storedConfig } from "../state/persistence";
import { presetCatalog } from "../state/presetCatalog";
import { slicer } from "../state/slicer";
import { invalidatedSlices, useApp, type ViewMode } from "../state/store";

export type RuleKind = "process" | "object" | "part" | "heightRange" | "printer" | "filament";

export type RuleChangeWriter = (
  edits: { key: string; value: OptionValue | undefined; original: unknown }[],
) => void | Promise<void>;

const MODE: Record<ViewMode, "simple" | "advanced" | "expert"> = {
  simple: "simple",
  advanced: "advanced",
  expert: "expert",
};

export function writeProcessChanges(edits: { key: string; value: OptionValue | undefined; original: unknown }[]) {
  const { presetSelection, overrides, processDraft, slice } = useApp.getState();
  const target = presetSelection ? processDraft : overrides;
  const next = { ...target };
  for (const { key, value, original } of edits) {
    if (value === undefined || JSON.stringify(value) === JSON.stringify(original)) delete next[key];
    else next[key] = value;
  }
  useApp.setState({
    ...(presetSelection ? { processDraft: next } : { overrides: next }),
    ...invalidatedSlices(slice),
  });
}

/** Decodes the core's corrections and hands them to `writer` (process preset by default). */
export function applyRuleChanges(
  changes: { key: string; value: string }[],
  values: OptionMap,
  writer: RuleChangeWriter = writeProcessChanges,
) {
  if (changes.length === 0) return Promise.resolve();
  return slicer.decodeConfigValues(changes.map(({ key, value }) => [key, value] as const)).then((decoded) =>
    writer(
      changes.map((change, index) => ({
        key: change.key,
        value: decoded[index] as OptionValue,
        original: values[change.key],
      })),
    ),
  );
}

export function saveAppConfig(writes: { key: string; value: string }[]) {
  for (const write of writes) {
    if (write.key === "no_warn_mixed_sublayer_variable_layer" && write.value === "1")
      saveConfig({ noWarnMixedSublayerVariableLayer: true });
  }
}

export async function loadPrinterValues(
  panel: ReturnType<typeof useApp.getState>["printerPanel"],
  selection: ReturnType<typeof useApp.getState>["presetSelection"],
  scene: ReturnType<typeof useApp.getState>["scene"],
): Promise<OptionMap> {
  if (panel?.options) return panel.options;
  if (scene?.settings) return { ...scene.settings.project, ...scene.settings.printer };
  if (!selection) return {};
  const catalog = await presetCatalog();
  const keys = await slicer.configRulePrinterKeys();
  const values = await catalog.presetValues("machine", [selection.printer], keys);
  return values[0] ?? {};
}

function valueText(value: unknown): string {
  if (Array.isArray(value)) return value.length ? String(value[0] ?? "") : "";
  return value === undefined || value === null ? "" : String(value);
}

function boolValue(value: unknown): boolean {
  const text = valueText(value).toLowerCase();
  return text === "1" || text === "true";
}

async function selectedFilamentFacts(
  selection: ReturnType<typeof useApp.getState>["presetSelection"],
  scene: ReturnType<typeof useApp.getState>["scene"],
): Promise<RuleFilamentSlotFacts[] | undefined> {
  if (!selection) return undefined;
  const names = selection.filaments;
  const lookup = [...new Set(names.filter(Boolean))];
  const catalog = await presetCatalog();
  const values = lookup.length
    ? await catalog.presetValues("filament", lookup, ["filament_type", "filament_soluble", "filament_is_support"])
    : [];
  const byName = new Map(lookup.map((name, index) => [name, values[index] ?? {}]));
  const slots = scene?.filamentSlots?.slots ?? [];
  return names.map((name, index) => {
    const item = byName.get(name) ?? {};
    return {
      filamentType: valueText(item.filament_type),
      filamentSoluble: boolValue(item.filament_soluble),
      filamentIsSupport: boolValue(item.filament_is_support),
      isMixed: slots[index]?.isMixed ?? false,
    };
  });
}

export async function loadRuleFacts(
  config: OptionMap,
  kind: RuleKind,
  filamentPage: RuleFilamentPage,
  variantSlot: number | undefined,
  mode: ViewMode,
  selection: ReturnType<typeof useApp.getState>["presetSelection"],
  scene: ReturnType<typeof useApp.getState>["scene"],
  printerPanel: ReturnType<typeof useApp.getState>["printerPanel"],
  plater: ReturnType<typeof useApp.getState>["plater"],
): Promise<RuleFacts> {
  const printer = await loadPrinterValues(printerPanel, selection, scene);
  const selected = await selectedFilamentFacts(selection, scene);
  const project: ProjectRuleFacts = plater
    ? await plater.configRuleProjectFacts(config, selected)
    : {
        modelMaterials: [],
        plateFilamentIds: {},
        hasVariableLayer: false,
        filaments:
          selected?.map(({ filamentType, filamentSoluble, filamentIsSupport }) => ({
            filamentType,
            filamentSoluble,
            filamentIsSupport,
          })) ?? [],
        mixedFilaments: selected?.map((slot) => slot.isMixed ?? false) ?? [],
      };
  const bedType = scene?.settings?.project?.curr_bed_type ?? selection?.bedType;
  return {
    printer,
    page: kind === "object" || kind === "part" || kind === "heightRange" ? kind : "global",
    filamentPage,
    bedType: typeof bedType === "string" ? bedType : null,
    mode: MODE[mode],
    variantIndex: variantSlot ?? -1,
    isBblPrinter: printerPanel?.bbl ?? false,
    filaments: project.filaments,
    mixedFilaments: project.mixedFilaments,
    modelMaterials: project.modelMaterials,
    hasVariableLayer: project.hasVariableLayer,
    noWarnMixedSublayerVariableLayer: storedConfig.noWarnMixedSublayerVariableLayer ?? false,
    plateFilamentIds: project.plateFilamentIds,
  };
}
