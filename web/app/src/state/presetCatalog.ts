import type { InstalledPrinters, ParsedPresetBundle, PlaterSession, PresetCatalog } from "@ares-slicer/wasm";
import type { DialogFilament } from "../sidebar/filamentDialog";
import { firstString } from "../sidebar/options";
import { loadSavedProcesses, saveConfig, saveProcessDocuments, storedConfig } from "./persistence";
import { FILAMENT_LIBRARY } from "./projectPresets";
import { slicer } from "./slicer";
import { useApp } from "./store";

/** Imported preset files, in import order, for the engine catalog. */
const importFiles: { input: Uint8Array; filename: string }[] = [];
type SavedProcess = { name: string; document: string; input: Uint8Array; parsed: ParsedPresetBundle };
const savedProcesses: SavedProcess[] = [];
let admittedProcesses: ParsedPresetBundle[] = [];
let savingProcess: string | undefined;
const PROCESS_FILENAME = "process.json";

export async function restoreSavedProcesses() {
  for (const document of loadSavedProcesses()) {
    const input = new TextEncoder().encode(document);
    const parsed = await slicer.parsePresetBundle(input, PROCESS_FILENAME);
    const name = parsed.profiles[0].name as string;
    savedProcesses.push({ name, document, input, parsed });
  }
}

export function collidingSavedProcess(imports: readonly ParsedPresetBundle[]): string | undefined {
  const names = importedNames(imports, "process");
  return savingProcess && names.has(savingProcess)
    ? savingProcess
    : savedProcesses.find(({ name }) => names.has(name))?.name;
}

let synced: {
  vendors: readonly string[];
  installed: InstalledPrinters | null;
  imports: number;
  catalog: PresetCatalog;
} | null = null;
let syncing: Promise<unknown> = Promise.resolve();
let guideCatalog: { vendors: string; catalog: PresetCatalog } | null = null;

/** Keeps the setup wizard's vendor catalog so the following vendor sync reuses its parsed vendors. */
export function installGuideCatalog(vendors: readonly string[], catalog: PresetCatalog) {
  if (guideCatalog && guideCatalog.catalog !== catalog) void guideCatalog.catalog.free();
  guideCatalog = { vendors: vendors.join("\0"), catalog };
}

export function discardGuideCatalog() {
  if (!guideCatalog) return;
  const { catalog } = guideCatalog;
  guideCatalog = null;
  void catalog.free();
}

function takeGuideCatalog(vendors: readonly string[]): PresetCatalog | undefined {
  if (!guideCatalog) return undefined;
  if (guideCatalog.vendors !== vendors.join("\0")) {
    discardGuideCatalog();
    return undefined;
  }
  const catalog = guideCatalog.catalog;
  guideCatalog = null;
  return catalog;
}

export function addImportFiles(files: readonly { input: Uint8Array; filename: string }[]) {
  importFiles.push(...files);
}

/**
 * The engine catalog (PresetBundle) of the installed vendors and imported
 * presets: rebuilt when the vendors change, imports added as they arrive, and
 * its printers' visibility set from the installed printers
 * (PresetBundle::load_installed_printers). Syncs run one at a time.
 */
export function presetCatalog(): Promise<PresetCatalog> {
  return catalogOperation(() => syncCatalog(true));
}

/** Load the selector's catalog before warming the project loader's preset bundle. */
export function startupPresetCatalog(): Promise<PresetCatalog> {
  return catalogOperation(() => syncCatalog(false));
}

export function warmProjectPresetBundle(): Promise<void> {
  return catalogOperation(async () => (await syncCatalog(false)).loadPresetBundle());
}

function catalogOperation<T>(operation: () => Promise<T>): Promise<T> {
  const next = syncing.then(operation);
  syncing = next.catch(() => undefined);
  return next;
}

export function publishProcess(
  source: string,
  name: string,
  edits: Record<string, string | string[]>,
  rememberSelection: () => void,
) {
  return catalogOperation(async () => {
    savingProcess = name;
    try {
      const catalog = await syncCatalog(true);
      if (savedProcesses.some((entry) => entry.name === name)) throw new Error("This preset name is unavailable.");
      const input = await catalog.processSaveAs(source, name, edits);
      const parsed = await slicer.parsePresetBundle(input, PROCESS_FILENAME);
      if (parsed.profiles.length !== 1 || parsed.profiles[0].name !== name || parsed.profiles[0].type !== "process") {
        throw new Error("The generated Process preset could not be imported.");
      }
      const document = new TextDecoder().decode(input);
      const previous = savedProcesses.map((entry) => entry.document);
      saveProcessDocuments([...previous, document]);
      try {
        await catalog.addImport(input, PROCESS_FILENAME);
        await catalog.loadPresetBundle();
        rememberSelection();
      } catch (error) {
        // Rebuild without the uncommitted document if the catalog or config write failed.
        synced = null;
        void catalog.free();
        saveProcessDocuments(previous);
        throw error;
      }
      savedProcesses.push({ name, document, input, parsed });
      publishSavedProcessImports([...admittedProcesses, parsed]);
    } finally {
      savingProcess = undefined;
    }
  });
}

function publishSavedProcessImports(admitted: ParsedPresetBundle[]) {
  const previous = new Set(admittedProcesses);
  admittedProcesses = admitted;
  useApp.setState(({ presetImports }) => ({
    presetImports: [...presetImports.filter((entry) => !previous.has(entry)), ...admitted],
  }));
}

async function syncCatalog(warmBundle: boolean): Promise<PresetCatalog> {
  const { vendors, installedPrinters } = useApp.getState();
  const rebuild = synced?.vendors !== vendors;
  const changed = rebuild || synced?.imports !== importFiles.length;
  if (!rebuild) discardGuideCatalog();
  if (rebuild) {
    const start = performance.now();
    void synced?.catalog.free();
    synced = null;
    let catalog = takeGuideCatalog(vendors);
    if (!catalog) {
      const { loadVendorJson } = await import("@ares-slicer/profiles");
      const loaded = await Promise.all([FILAMENT_LIBRARY, ...vendors].map(loadVendorJson));
      catalog = await slicer.createPresetCatalog();
      const encoder = new TextEncoder();
      try {
        for (const json of loaded) await catalog.addVendor(encoder.encode(json));
      } catch (error) {
        void catalog.free();
        throw error;
      }
    }
    performance.measure("ares:catalog-build", { start });
    synced = { vendors, installed: null, imports: 0, catalog };
    // The installed vendors changed: the plater's vendor test reads the new set.
    await useApp.getState().plater?.setInstalledVendors(catalog);
  }
  if (!synced) throw new Error("Preset catalog could not be initialized");
  if (synced.installed !== installedPrinters) {
    await synced.catalog.setInstalledPrinters(installedPrinters);
    synced.installed = installedPrinters;
  }
  for (const { input, filename } of importFiles.slice(synced.imports)) await synced.catalog.addImport(input, filename);
  synced.imports = importFiles.length;
  if (rebuild && savedProcesses.length) {
    const admitted: ParsedPresetBundle[] = [];
    for (const { name, input, parsed } of savedProcesses) {
      if (await synced.catalog.processNameTaken(name)) {
        useApp.setState({
          loadError: `Saved Process preset "${name}" conflicts with another preset and was not loaded.`,
        });
        continue;
      }
      await synced.catalog.addImport(input, PROCESS_FILENAME);
      admitted.push(parsed);
    }
    publishSavedProcessImports(admitted);
  }
  // PresetBundle::load_presets at startup (GUI_App.cpp:3723) and after the wizard (ConfigWizard.cpp:2597):
  // the project load that follows selects from these presets instead of loading them again.
  if (changed && warmBundle) await synced.catalog.loadPresetBundle();
  return synced.catalog;
}

/**
 * Hands a new plater the installed system vendors (`PresetBundle::vendors`), which the arrange's
 * vendor test reads; `syncCatalog` hands them again when the installed vendors change.
 */
export async function installVendors(plater: PlaterSession) {
  await plater.setInstalledVendors(await presetCatalog());
}

/** The installed printers and the printer models of the printer combo's "System presets" group. */
export async function updateSystemPrinters(loadedCatalog?: PresetCatalog) {
  const { installedPrinters } = useApp.getState();
  try {
    const catalog = loadedCatalog ?? (await presetCatalog());
    const [printers, models] = await Promise.all([catalog.printers(), catalog.printerModels()]);
    if (useApp.getState().installedPrinters === installedPrinters) {
      useApp.setState({
        systemPrinters: printers.filter((printer) => printer.vendor !== "user"),
        printerModels: models.map(({ model }) => model),
      });
      return printers;
    }
  } catch (error) {
    useApp.setState({ loadError: (error as Error).message });
  }
}

/** PresetBundle::load_installed_filaments (PresetBundle.cpp:3757-3816) over the stored set. */
export async function updateInstalledFilaments() {
  const { installedPrinters } = useApp.getState();
  const installed = await (await presetCatalog()).installedFilaments(storedConfig.installedFilaments);
  if (useApp.getState().installedPrinters !== installedPrinters) return;
  saveConfig({ installedFilaments: installed });
  useApp.setState({ installedFilaments: new Set(installed) });
}

/**
 * The system filaments of the filament dialog for the selected printer, with their type and vendor
 * (GuideFrame::GetFilamentInfo, WebGuideDialog.cpp:1035): the compatible ones (common.js:86-117).
 */
export async function dialogFilaments(printer: string): Promise<DialogFilament[]> {
  const catalog = await presetCatalog();
  const user = importedNames(useApp.getState().presetImports, "filament");
  const names = (await catalog.filterCompatible(printer)).filaments.filter((name) => !user.has(name));
  const values = await catalog.presetValues("filament", names, ["filament_type", "filament_vendor"]);
  return names.map((name, index) => ({
    name,
    type: firstString(values[index], "filament_type") ?? "",
    vendor: firstString(values[index], "filament_vendor") ?? "",
  }));
}

/** The filament dialog's result (GuideFrame::SaveProfile): the new installed set. */
export function setInstalledFilaments(installed: string[]) {
  saveConfig({ installedFilaments: [...installed].sort() });
  useApp.setState({ installedFilaments: new Set(installed) });
}

/** Names of the imported presets of one `type`, for the "User presets" group. */
export function importedNames(
  imports: readonly ParsedPresetBundle[],
  type: "machine" | "process" | "filament",
): Set<string> {
  return new Set(
    imports.flatMap(({ profiles }) =>
      profiles.filter((profile) => profile.type === type).map((profile) => profile.name as string),
    ),
  );
}
