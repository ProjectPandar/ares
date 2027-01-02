import type {
  OptionMap,
  OptionValue,
  PresetCatalog,
  RuleFacts,
  RuleFilamentFacts,
  RuleFilamentPage,
  RuleFilamentSlotFacts,
  RulePrinterPage,
  RuleSceneFacts,
} from "@ares-slicer/wasm";
import { saveConfig, storedConfig } from "../state/persistence";
import { presetCatalog, presetCatalogRevision } from "../state/presetCatalog";
import { slicer } from "../state/slicer";
import { invalidatedSlices, useApp, type ViewMode } from "../state/store";
import { setPrinterOverride } from "../state/printerDraft";
import { decodeRuleValues } from "./configRulesWorkerClient";

export type RuleKind = "process" | "object" | "part" | "heightRange" | "printer" | "filament";

export type RuleEdit = { key: string; value: OptionValue | undefined; original: unknown };
export type RuleChangeWriter = (edits: RuleEdit[]) => void | Promise<void>;

type AppState = ReturnType<typeof useApp.getState>;

const MODE: Record<ViewMode, "simple" | "advanced" | "expert"> = {
  simple: "simple",
  advanced: "advanced",
  expert: "expert",
};

const EMPTY_SCENE_FACTS: RuleSceneFacts = {
  usedFilaments: [],
  hasVariableLayer: false,
  filaments: [],
  mixedFilaments: [],
};

export function writePrinterChanges(edits: RuleEdit[]) {
  for (const { key, value, original } of edits) setPrinterOverride(key, value, original);
}

export function writeProcessChanges(edits: RuleEdit[]) {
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

/** The core's corrections as edits of `values`. */
export async function ruleCorrections(
  changes: { key: string; value: string }[],
  values: OptionMap,
): Promise<RuleEdit[]> {
  if (changes.length === 0) return [];
  const decoded = await decodeRuleValues(changes.map(({ key, value }) => [key, value]));
  return changes.map(({ key }, index) => ({ key, value: decoded[index] as OptionValue, original: values[key] }));
}

export function saveAppConfig(writes: { key: string; value: string }[]) {
  for (const write of writes) {
    if (write.key === "no_warn_mixed_sublayer_variable_layer" && write.value === "1")
      saveConfig({ noWarnMixedSublayerVariableLayer: true });
  }
}

// Cached facts prefetched when the scene/selection changes, so rule calls in the rules worker
// never consume the slicer worker's queue while a slice is running.
const sceneFactsCache = new WeakMap<object, { scene: object; promise: Promise<RuleSceneFacts> }>();
let printerKeysPromise: Promise<string[]> | null = null;
let plateSelectorsPromise: Promise<{ key: string; defaultValue: number }[]> | null = null;
const printerValuesCache = new Map<string, Promise<OptionMap>>();
const selectedFactsCache = new Map<string, Promise<RuleFilamentSlotFacts[] | undefined>>();
let seenCatalogRevision = -1;

/** Drops cached preset-name facts when the catalog contents change. */
function refreshFactsCaches() {
  const revision = presetCatalogRevision();
  if (revision === seenCatalogRevision) return;
  seenCatalogRevision = revision;
  printerValuesCache.clear();
  selectedFactsCache.clear();
}

function loadPrinterKeys() {
  if (!printerKeysPromise) {
    printerKeysPromise = slicer.configRulePrinterKeys().catch((error) => {
      printerKeysPromise = null;
      throw error;
    });
  }
  return printerKeysPromise;
}

function loadPlateSelectors() {
  if (!plateSelectorsPromise) {
    plateSelectorsPromise = slicer.configRulePlateFilamentSelectors().catch((error) => {
      plateSelectorsPromise = null;
      throw error;
    });
  }
  return plateSelectorsPromise;
}

function sceneFactsFor(plater: AppState["plater"], scene: AppState["scene"]): Promise<RuleSceneFacts> {
  if (!plater || !scene) return Promise.resolve(EMPTY_SCENE_FACTS);
  const cached = sceneFactsCache.get(plater);
  if (cached && cached.scene === scene) return cached.promise;
  const promise = plater.configRuleSceneFacts();
  sceneFactsCache.set(plater, { scene, promise });
  return promise;
}

export async function loadPrinterValues(
  panel: AppState["printerPanel"],
  selection: AppState["presetSelection"],
  scene: AppState["scene"],
): Promise<OptionMap> {
  refreshFactsCaches();
  if (panel?.options) return panel.options;
  if (!selection) return { ...scene?.settings?.project, ...scene?.settings?.printer };
  const key = selection.printer;
  let promise = printerValuesCache.get(key);
  if (!promise) {
    promise = (async () => {
      const catalog = await presetCatalog();
      const keys = await loadPrinterKeys();
      const values = await catalog.presetValues("machine", [selection.printer], keys);
      return values[0] ?? {};
    })();
    printerValuesCache.set(key, promise);
    promise.catch(() => {
      if (printerValuesCache.get(key) === promise) printerValuesCache.delete(key);
    });
  }
  return promise;
}

function valueText(value: unknown): string {
  if (Array.isArray(value)) return value.length ? String(value[0] ?? "") : "";
  return value === undefined || value === null ? "" : String(value);
}

function boolValue(value: unknown): boolean {
  const text = valueText(value).toLowerCase();
  return text === "1" || text === "true";
}

function selectedFactsKey(selection: AppState["presetSelection"], scene: AppState["scene"]): string {
  const slots = scene?.filamentSlots?.slots ?? [];
  return JSON.stringify([selection?.filaments ?? null, slots.map((slot) => Boolean(slot.isMixed))]);
}

const FILAMENT_FACT_KEYS = ["filament_type", "filament_soluble", "filament_is_support"];

/**
 * Reads the selected filaments' rule values. This is the single place for the
 * edited copy of a filament to replace its catalog preset values.
 */
async function selectedFilamentValues(catalog: PresetCatalog, names: readonly string[]): Promise<OptionMap[]> {
  if (names.length === 0) return [];
  return catalog.presetValues("filament", [...names], FILAMENT_FACT_KEYS);
}

async function selectedFilamentFacts(
  selection: AppState["presetSelection"],
  scene: AppState["scene"],
): Promise<RuleFilamentSlotFacts[] | undefined> {
  refreshFactsCaches();
  if (!selection) return undefined;
  const key = selectedFactsKey(selection, scene);
  let promise = selectedFactsCache.get(key);
  if (!promise) {
    promise = (async () => {
      const names = selection.filaments;
      const lookup = [...new Set(names.filter(Boolean))];
      const values = await selectedFilamentValues(await presetCatalog(), lookup);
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
    })();
    selectedFactsCache.set(key, promise);
    promise.catch(() => {
      if (selectedFactsCache.get(key) === promise) selectedFactsCache.delete(key);
    });
  }
  return promise;
}

export async function loadRuleFacts(
  config: OptionMap,
  kind: RuleKind,
  filamentPage: RuleFilamentPage,
  printerPage: RulePrinterPage,
  variantSlot: number | undefined,
  mode: ViewMode,
  selection: AppState["presetSelection"],
  scene: AppState["scene"],
  printerPanel: AppState["printerPanel"],
  plater: AppState["plater"],
): Promise<RuleFacts> {
  refreshFactsCaches();
  const [printer, selected, sceneFacts, selectors] = await Promise.all([
    loadPrinterValues(printerPanel, selection, scene),
    selectedFilamentFacts(selection, scene),
    sceneFactsFor(plater, scene),
    loadPlateSelectors(),
  ]);
  const filaments: RuleFilamentFacts[] = selected
    ? selected.map(({ filamentType, filamentSoluble, filamentIsSupport }) => ({
        filamentType,
        filamentSoluble,
        filamentIsSupport,
      }))
    : sceneFacts.filaments;
  const mixedFilaments = selected ? selected.map((slot) => slot.isMixed ?? false) : sceneFacts.mixedFilaments;
  const types = filaments.map((filament) => filament.filamentType ?? "");
  const modelMaterials = [
    ...new Set(
      sceneFacts.usedFilaments.map((id) => types[id - 1]).filter((material): material is string => Boolean(material)),
    ),
  ].sort();
  const plateFilamentIds: Record<string, number> = {};
  for (const { key, defaultValue } of selectors) {
    const text = valueText(config[key]);
    const parsed = text === "" ? defaultValue : Number(text);
    plateFilamentIds[key] = Number.isFinite(parsed) ? parsed : defaultValue;
  }
  const currentBedType = config.curr_bed_type;
  const bedType =
    typeof currentBedType === "string" && currentBedType !== ""
      ? currentBedType
      : (selection?.bedType ?? scene?.settings?.project?.curr_bed_type);
  return {
    printer,
    page: kind === "object" || kind === "part" || kind === "heightRange" ? kind : "global",
    filamentPage,
    printerPage,
    bedType: typeof bedType === "string" ? bedType : null,
    mode: MODE[mode],
    variantIndex: variantSlot ?? -1,
    isBblPrinter: printerPanel?.bbl ?? false,
    filaments,
    mixedFilaments,
    modelMaterials,
    hasVariableLayer: sceneFacts.hasVariableLayer,
    noWarnMixedSublayerVariableLayer: storedConfig.noWarnMixedSublayerVariableLayer ?? false,
    plateFilamentIds,
  };
}

function prefetchRuleFacts() {
  refreshFactsCaches();
  const { plater, scene, presetSelection, printerPanel } = useApp.getState();
  if (plater && scene) void sceneFactsFor(plater, scene).catch(() => undefined);
  void loadPrinterKeys().catch(() => undefined);
  void loadPlateSelectors().catch(() => undefined);
  if (!presetSelection) return;
  void selectedFilamentFacts(presetSelection, scene).catch(() => undefined);
  void loadPrinterValues(printerPanel, presetSelection, scene).catch(() => undefined);
}

let prefetchSubscribed = false;

/** Starts fetching the cached rule facts whenever the scene or selection changes. */
export function ensureRuleFactsPrefetch() {
  if (prefetchSubscribed) return;
  prefetchSubscribed = true;
  useApp.subscribe((state, previous) => {
    if (
      state.plater !== previous.plater ||
      state.scene !== previous.scene ||
      state.presetSelection !== previous.presetSelection ||
      state.printerPanel !== previous.printerPanel ||
      state.presetImports !== previous.presetImports ||
      state.vendors !== previous.vendors ||
      state.installedPrinters !== previous.installedPrinters
    ) {
      prefetchRuleFacts();
    }
  });
  prefetchRuleFacts();
}

ensureRuleFactsPrefetch();
