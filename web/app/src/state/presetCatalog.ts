import type {
  InstalledPrinters,
  ParsedPresetBundle,
  PlaterSession,
  PresetCatalog,
  PresetKind,
} from "@ares-slicer/wasm";
import { strToU8, zipSync } from "fflate";
import type { DialogFilament } from "../sidebar/filamentDialog";
import { firstString } from "../sidebar/options";
import {
  deleteImport,
  loadSavedPresets,
  putImport,
  saveConfig,
  savePresetDocuments,
  storedConfig,
  takeSavedPresetNotice,
  type SavedPresetKind,
} from "./persistence";
import { FILAMENT_LIBRARY } from "./projectPresets";
import { slicer } from "./slicer";
import { useApp } from "./store";

/** Imported preset files, in import order, for the engine catalog. */
type ImportFile = {
  input: Uint8Array;
  filename: string;
  parsed: ParsedPresetBundle;
  key?: IDBValidKey;
};
const importFiles: ImportFile[] = [];
let catalogRevision = 0;

/** Changes whenever the preset catalog contents change (import, save, overwrite, delete). */
export function presetCatalogRevision(): number {
  return catalogRevision;
}

export function markPresetCatalogChanged(): void {
  catalogRevision += 1;
}

type SavedPreset = {
  kind: SavedPresetKind;
  name: string;
  document: string;
  input: Uint8Array;
  parsed: ParsedPresetBundle;
};
const savedPresets: SavedPreset[] = [];
const admittedPresets = new Map<SavedPresetKind, ParsedPresetBundle[]>();
let savingPreset: { kind: SavedPresetKind; name: string } | undefined;
const SAVED_KINDS: SavedPresetKind[] = ["process", "machine", "filament"];
const presetFilename = (kind: SavedPresetKind) => `${kind}.json`;

export async function restoreSavedProcesses() {
  for (const kind of SAVED_KINDS) {
    for (const document of loadSavedPresets(kind)) {
      const input = new TextEncoder().encode(document);
      const parsed = await slicer.parsePresetBundle(input, presetFilename(kind));
      const name = parsed.profiles[0].name as string;
      savedPresets.push({ kind, name, document, input, parsed });
    }
  }
  const notice = takeSavedPresetNotice();
  if (notice) useApp.setState({ presetLoadNotice: notice });
}

export function collidingSavedPreset(
  kind: SavedPresetKind,
  imports: readonly ParsedPresetBundle[],
): string | undefined {
  const names = importedNames(imports, kind);
  return savingPreset?.kind === kind && names.has(savingPreset.name)
    ? savingPreset.name
    : savedPresets.find((entry) => entry.kind === kind && names.has(entry.name))?.name;
}

export function collidingSavedProcess(imports: readonly ParsedPresetBundle[]): string | undefined {
  return collidingSavedPreset("process", imports);
}

let synced: {
  vendors: readonly string[];
  installed: InstalledPrinters | null;
  imports: number;
  catalog: PresetCatalog;
} | null = null;
let syncing: Promise<unknown> = Promise.resolve();

export function addImportFiles(files: readonly ImportFile[]) {
  if (files.length === 0) return;
  importFiles.push(...files);
  markPresetCatalogChanged();
}

function bundleBytes(profiles: readonly unknown[], bundle: unknown): Uint8Array {
  const members: Record<string, Uint8Array> = {};
  profiles.forEach((profile, index) => {
    members[`preset_${index}.json`] = strToU8(JSON.stringify(profile));
  });
  if (bundle) members["bundle_structure.json"] = strToU8(JSON.stringify(bundle));
  return zipSync(members);
}

function findImportedPreset(kind: SavedPresetKind, name: string): ImportFile | undefined {
  return importFiles.find((entry) =>
    entry.parsed.profiles.some((profile) => profile.type === kind && profile.name === name),
  );
}

async function removeImportedPreset(kind: SavedPresetKind, name: string): Promise<boolean> {
  const entry = findImportedPreset(kind, name);
  if (!entry) return false;
  const oldParsed = entry.parsed;
  const remaining = oldParsed.profiles.filter((profile) => !(profile.type === kind && profile.name === name));
  let replacement: ParsedPresetBundle | undefined;
  if (remaining.length === 0) {
    importFiles.splice(importFiles.indexOf(entry), 1);
    if (entry.key !== undefined) await deleteImport(entry.key);
  } else {
    const bytes = bundleBytes(remaining, oldParsed.bundle);
    replacement = await slicer.parsePresetBundle(bytes, entry.filename);
    entry.input = bytes;
    entry.parsed = replacement;
    if (!entry.filename.endsWith(".orca_bundle"))
      entry.filename = `${entry.filename.replace(/\.json$/i, "")}.orca_bundle`;
    if (entry.key !== undefined) await putImport(entry.key, { filename: entry.filename, bytes });
  }
  useApp.setState(({ presetImports }) => ({
    presetImports: [...presetImports.filter((parsed) => parsed !== oldParsed), ...(replacement ? [replacement] : [])],
  }));
  if (synced) synced.imports = importFiles.length;
  markPresetCatalogChanged();
  return true;
}

function bundleBytes(profiles: readonly unknown[], bundle: unknown): Uint8Array {
  const members: Record<string, Uint8Array> = {};
  profiles.forEach((profile, index) => {
    members[`preset_${index}.json`] = strToU8(JSON.stringify(profile));
  });
  if (bundle) members["bundle_structure.json"] = strToU8(JSON.stringify(bundle));
  return zipSync(members);
}

function findImportedPreset(kind: SavedPresetKind, name: string): ImportFile | undefined {
  return importFiles.find((entry) =>
    entry.parsed.profiles.some((profile) => profile.type === kind && profile.name === name),
  );
}

async function removeImportedPreset(kind: SavedPresetKind, name: string): Promise<boolean> {
  const entry = findImportedPreset(kind, name);
  if (!entry) return false;
  const oldParsed = entry.parsed;
  const remaining = oldParsed.profiles.filter((profile) => !(profile.type === kind && profile.name === name));
  let replacement: ParsedPresetBundle | undefined;
  if (remaining.length === 0) {
    importFiles.splice(importFiles.indexOf(entry), 1);
    if (entry.key !== undefined) await deleteImport(entry.key);
  } else {
    const bytes = bundleBytes(remaining, oldParsed.bundle);
    replacement = await slicer.parsePresetBundle(bytes, entry.filename);
    entry.input = bytes;
    entry.parsed = replacement;
    if (!entry.filename.endsWith(".orca_bundle"))
      entry.filename = `${entry.filename.replace(/\.json$/i, "")}.orca_bundle`;
    if (entry.key !== undefined) await putImport(entry.key, { filename: entry.filename, bytes });
  }
  useApp.setState(({ presetImports }) => ({
    presetImports: [...presetImports.filter((parsed) => parsed !== oldParsed), ...(replacement ? [replacement] : [])],
  }));
  if (synced) synced.imports = importFiles.length;
  return true;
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

export function deleteSavedPreset(kind: SavedPresetKind, name: string) {
  return catalogOperation(async () => {
    const catalog = await syncCatalog(true);
    const deleted = await catalog.deletePreset(kind as PresetKind, name);
    if (!deleted) throw new Error("The preset cannot be deleted.");
    const removed = savedPresets.find((entry) => entry.kind === kind && entry.name === name);
    if (removed) {
      savedPresets.splice(savedPresets.indexOf(removed), 1);
      savePresetDocuments(
        kind,
        savedPresets.filter((entry) => entry.kind === kind).map((entry) => entry.document),
      );
      const admitted = (admittedPresets.get(kind) ?? []).filter((entry) => entry.profiles[0].name !== name);
      publishSavedPresetImports(kind, admitted);
    }
    await removeImportedPreset(kind, name);
    markPresetCatalogChanged();
    return true;
  });
}

export function publishPreset(
  kind: SavedPresetKind,
  source: string,
  name: string,
  edits: Record<string, string | string[]>,
  rememberSelection: () => void,
  options: import("@ares-slicer/wasm").PresetSaveOptions = {},
) {
  return catalogOperation(async () => {
    savingPreset = { kind, name };
    try {
      const catalog = await syncCatalog(true);
      const existing = savedPresets.find((entry) => entry.kind === kind && entry.name === name);
      if (existing && !options.overwrite) throw new Error("This preset name is unavailable.");
      const input =
        kind === "process"
          ? await catalog.processSaveAs(source, name, edits, options)
          : await catalog.presetSaveAs(kind as PresetKind, source, name, edits, options);
      const filename = presetFilename(kind);
      const parsed = await slicer.parsePresetBundle(input, filename);
      if (parsed.profiles.length !== 1 || parsed.profiles[0].name !== name || parsed.profiles[0].type !== kind) {
        throw new Error(`The generated ${kind} preset could not be imported.`);
      }
      const document = new TextDecoder().decode(input);
      const projectDocument = (JSON.parse(document) as { from?: string }).from === "project";
      const imported = findImportedPreset(kind, name);
      const previous = savedPresets
        .filter((entry) => entry.kind === kind && entry.name !== name)
        .map((entry) => entry.document);
      if (!projectDocument) savePresetDocuments(kind, [...previous, document]);
      try {
        if (existing || imported || options.overwrite) await catalog.replaceImport(input, filename);
        else await catalog.addImport(input, filename);
        await catalog.loadPresetBundle();
        rememberSelection();
      } catch (error) {
        // Rebuild without the uncommitted document if the catalog or config write failed.
        synced = null;
        void catalog.free();
        savePresetDocuments(
          kind,
          savedPresets.filter((entry) => entry.kind === kind).map((entry) => entry.document),
        );
        throw error;
      }
      if (imported) await removeImportedPreset(kind, name);
      if (!projectDocument) {
        if (existing) savedPresets.splice(savedPresets.indexOf(existing), 1);
        savedPresets.push({ kind, name, document, input, parsed });
      }
      publishSavedPresetImports(kind, [
        ...(admittedPresets.get(kind) ?? []).filter((entry) => entry.profiles[0].name !== name),
        parsed,
      ]);
      markPresetCatalogChanged();
    } finally {
      savingPreset = undefined;
    }
  });
}

export function publishProcess(
  source: string,
  name: string,
  edits: Record<string, string | string[]>,
  rememberSelection: () => void,
  options: import("@ares-slicer/wasm").PresetSaveOptions = {},
) {
  return publishPreset("process", source, name, edits, rememberSelection, options);
}

function publishSavedPresetImports(kind: SavedPresetKind, admitted: ParsedPresetBundle[]) {
  const previous = new Set(admittedPresets.get(kind) ?? []);
  admittedPresets.set(kind, admitted);
  useApp.setState(({ presetImports }) => ({
    presetImports: [...presetImports.filter((entry) => !previous.has(entry)), ...admitted],
  }));
}

async function syncCatalog(warmBundle: boolean): Promise<PresetCatalog> {
  const { vendors, installedPrinters } = useApp.getState();
  const rebuild = synced?.vendors !== vendors;
  const changed = rebuild || synced?.imports !== importFiles.length;
  if (rebuild) {
    const start = performance.now();
    void synced?.catalog.free();
    synced = null;
    const { loadVendorJson } = await import("@ares-slicer/profiles");
    const loaded = await Promise.all([FILAMENT_LIBRARY, ...vendors].map(loadVendorJson));
    const catalog = await slicer.createPresetCatalog();
    const encoder = new TextEncoder();
    try {
      for (const json of loaded) await catalog.addVendor(encoder.encode(json));
    } catch (error) {
      void catalog.free();
      throw error;
    }
    performance.measure("ares:catalog-build", { start });
    synced = { vendors, installed: null, imports: 0, catalog };
    // The installed vendors changed: the plater's vendor test reads the new set.
    await useApp.getState().plater?.setInstalledVendors(catalog);
  }
  if (!synced) throw new Error("Preset catalog could not be initialized");
  let revisionChanged = rebuild;
  if (synced.installed !== installedPrinters) {
    await synced.catalog.setInstalledPrinters(installedPrinters);
    synced.installed = installedPrinters;
    revisionChanged = true;
  }
  for (const { input, filename } of importFiles.slice(synced.imports)) await synced.catalog.addImport(input, filename);
  synced.imports = importFiles.length;
  if (rebuild && savedPresets.length) {
    for (const kind of SAVED_KINDS) {
      const admitted: ParsedPresetBundle[] = [];
      for (const { name, input, parsed } of savedPresets.filter((entry) => entry.kind === kind)) {
        const taken =
          kind === "process"
            ? await synced.catalog.processNameTaken(name)
            : await synced.catalog.presetNameTaken(kind as PresetKind, name);
        if (taken) {
          useApp.setState({
            loadError: `Saved ${kind} preset "${name}" conflicts with another preset and was not loaded.`,
          });
          continue;
        }
        await synced.catalog.addImport(input, presetFilename(kind));
        admitted.push(parsed);
      }
      publishSavedPresetImports(kind, admitted);
    }
  }
  // PresetBundle::load_presets at startup (GUI_App.cpp:3723) and after the wizard (ConfigWizard.cpp:2597):
  // the project load that follows selects from these presets instead of loading them again.
  if (changed && warmBundle) await synced.catalog.loadPresetBundle();
  if (revisionChanged) markPresetCatalogChanged();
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
