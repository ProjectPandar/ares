/**
 * Browser-only AppConfig: the selections and preferences OrcaSlicer keeps in its
 * app config (PresetBundle::export_selections, PresetBundle.cpp:2917-2980), in one
 * versioned localStorage record, and the imported preset files in IndexedDB. A
 * record or import entry that does not match its schema is deleted.
 */
import type { CadImportOptions, InstalledPrinters } from "@ares-slicer/wasm";
import type { ModelFile, Theme, ViewMode } from "./store";

const CONFIG_KEY = "ares.config";
const VERSION = 1;

/** A Pandar Hub sign-in (GUI_App::request_login): the tenant token its web login ticket exchanged for. */
export interface CloudSession {
  token: string;
  /** RFC 3339. */
  expiresAt: string;
  tenantId: string;
  tenantName: string;
  userName: string;
}

/** The Cloud menu's Pandar Hub and its session, absent once signed out. */
export interface CloudConfig {
  hubUrl: string;
  session?: CloudSession;
}

/** Per-printer settings (AppConfig::set_printer_setting, AppConfig.hpp:239-249). */
export interface PrinterSettings {
  /** `print` */
  process?: string;
  /** `filament`, `filament_01`, ... */
  filaments: string[];
  /** `curr_bed_type`, a `curr_bed_type` enum value. */
  bedType?: string;
  /** `filament_colors`, `filament_multi_colors`, `filament_color_types`: the project palette (PresetBundle.cpp:4264-4273). */
  filamentColours?: string[];
  filamentMultiColours?: string[];
  filamentColourTypes?: string[];
  /** `flush_volumes_matrix`, `flush_volumes_vector`, `flush_multiplier`, each value std::to_string's six decimals (4279-4292). */
  flushVolumesMatrix?: number[];
  flushVolumesVector?: number[];
  flushMultiplier?: number[];
}

export interface StoredConfig {
  theme: Theme;
  /** `user_mode` (GUI_App.cpp:7775-7802). */
  mode: ViewMode;
  /** `show_gcode_window` (AppConfig.cpp:301-302). */
  gcodeWindow: boolean;
  /** Section `vendors` (`AppConfig::VendorMap`): the setup wizard's installed printer models and nozzles. */
  installedPrinters: InstalledPrinters;
  /** Section `presets`: the selected printer, if a preset printer is selected. */
  printer: string | null;
  /** Printer settings by printer preset name. */
  printers: Record<string, PrinterSettings>;
  /** Section `filaments`: the installed system filaments (PresetBundle::load_installed_filaments). */
  installedFilaments: string[];
  /** Section `nozzle_volume_types` by printer (AppConfig.cpp:1555-1580). */
  nozzleVolumeTypes: Record<string, string[]>;
  /** `prefered_filament_map_mode` (FilamentGroupPopup.cpp:25-48). */
  preferredFilamentMapMode: "Auto For Flush" | "Auto For Match" | "Manual";
  /** Section `arrange` (GLCanvas3D.cpp:1526-1561), app-config strings by key; absent in older records. */
  arrange?: Record<string, string>;
  /** STEP import defaults (`linear_deflection`, `angle_deflection`, `is_split_compound`, AppConfig.cpp:699-706). */
  stepImport?: CadImportOptions;
  /** The Pandar Hub of the Cloud menu; absent until a first sign-in. */
  cloud?: CloudConfig;
}

const DEFAULTS: StoredConfig = {
  theme: "dark",
  // OrcaSlicer starts in simple mode (GUI_App::get_saved_mode).
  mode: "simple",
  gcodeWindow: true,
  installedPrinters: {},
  printer: null,
  printers: {},
  installedFilaments: [],
  nozzleVolumeTypes: {},
  // AppConfig.cpp:456-457.
  preferredFilamentMapMode: "Auto For Flush",
};

const isRecord = (value: unknown): value is Record<string, unknown> =>
  typeof value === "object" && value !== null && !Array.isArray(value);
const isStrings = (value: unknown): value is string[] =>
  Array.isArray(value) && value.every((item) => typeof item === "string");
const isOptionalString = (value: unknown) => value === undefined || typeof value === "string";
const isOptionalStrings = (value: unknown) => value === undefined || isStrings(value);
const isOptionalNumbers = (value: unknown) =>
  value === undefined || (Array.isArray(value) && value.every((item) => typeof item === "number"));

function isPrinterSettings(value: unknown): value is PrinterSettings {
  return (
    isRecord(value) &&
    isOptionalString(value.process) &&
    isStrings(value.filaments) &&
    isOptionalString(value.bedType) &&
    [value.filamentColours, value.filamentMultiColours, value.filamentColourTypes].every(isOptionalStrings) &&
    [value.flushVolumesMatrix, value.flushVolumesVector, value.flushMultiplier].every(isOptionalNumbers)
  );
}

function isCloudConfig(value: unknown): value is CloudConfig {
  const session = isRecord(value) ? value.session : undefined;
  return (
    isRecord(value) &&
    typeof value.hubUrl === "string" &&
    (session === undefined ||
      (isRecord(session) &&
        [session.token, session.expiresAt, session.tenantId, session.tenantName, session.userName].every(
          (item) => typeof item === "string",
        )))
  );
}

function isStepImport(value: unknown): value is CadImportOptions {
  return (
    isRecord(value) &&
    typeof value.linearDeflection === "number" &&
    Number.isFinite(value.linearDeflection) &&
    value.linearDeflection >= 0.001 &&
    value.linearDeflection <= 0.1 &&
    typeof value.angleDeflection === "number" &&
    Number.isFinite(value.angleDeflection) &&
    value.angleDeflection >= 0.01 &&
    value.angleDeflection <= 1.0 &&
    typeof value.splitCompound === "boolean"
  );
}

function isStoredConfig(value: Record<string, unknown>): boolean {
  return (
    (value.theme === "dark" || value.theme === "light") &&
    (value.mode === "simple" || value.mode === "advanced" || value.mode === "expert") &&
    typeof value.gcodeWindow === "boolean" &&
    isRecord(value.installedPrinters) &&
    Object.values(value.installedPrinters).every(
      (models) => isRecord(models) && Object.values(models).every(isStrings),
    ) &&
    (value.printer === null || typeof value.printer === "string") &&
    isRecord(value.printers) &&
    Object.values(value.printers).every(isPrinterSettings) &&
    isStrings(value.installedFilaments) &&
    isRecord(value.nozzleVolumeTypes) &&
    Object.values(value.nozzleVolumeTypes).every(isStrings) &&
    ["Auto For Flush", "Auto For Match", "Manual"].includes(value.preferredFilamentMapMode as string) &&
    (value.arrange === undefined ||
      (isRecord(value.arrange) && Object.values(value.arrange).every((item) => typeof item === "string"))) &&
    (value.stepImport === undefined || isStepImport(value.stepImport)) &&
    (value.cloud === undefined || isCloudConfig(value.cloud))
  );
}

/** The stored record, or null after deleting an old or malformed one. */
function loadConfig(): StoredConfig | null {
  // Unversioned keys of earlier builds are dropped, not migrated.
  for (const key of ["ares.theme", "ares.mode", "ares.gcodeWindow", "ares.vendors"]) localStorage.removeItem(key);
  const text = localStorage.getItem(CONFIG_KEY);
  if (text !== null) {
    try {
      const { version, ...config } = JSON.parse(text) as Record<string, unknown>;
      // The vendor-level `vendors` field of earlier builds is dropped, not expanded into models:
      // no printer is installed, so the setup wizard opens.
      delete config.vendors;
      // The manual Pandar print host of earlier builds is dropped: the Cloud sign-in replaces it.
      delete config.printHost;
      config.installedPrinters ??= {};
      if (version === VERSION && isStoredConfig(config)) return config as unknown as StoredConfig;
    } catch {
      // Not JSON: dropped below.
    }
    localStorage.removeItem(CONFIG_KEY);
  }
  return null;
}

const loaded = loadConfig();

/** Whether an `ares.config` record was loaded (`GUI_App::m_app_conf_exists`). */
export const storedConfigExists = loaded !== null;

export const storedConfig: StoredConfig = loaded ?? DEFAULTS;

export function saveConfig(patch: Partial<StoredConfig>) {
  localStorage.setItem(CONFIG_KEY, JSON.stringify({ version: VERSION, ...storedConfig, ...patch }));
  Object.assign(storedConfig, patch);
}

export type SavedPresetKind = "process" | "machine" | "filament";
const SAVED_PRESETS: Record<SavedPresetKind, { key: string; type: string; id: string }> = {
  process: { key: "ares.processPresets", type: "process", id: "print_settings_id" },
  machine: { key: "ares.machinePresets", type: "machine", id: "printer_settings_id" },
  filament: { key: "ares.filamentPresets", type: "filament", id: "filament_settings_id" },
};

/** Browser-only store of native preset documents, separate from selections and imported files. */
let savedPresetNotice: string | null = null;

/** Notice about skipped stored preset documents, shown once in the shell. */
export function takeSavedPresetNotice(): string | null {
  const notice = savedPresetNotice;
  savedPresetNotice = null;
  return notice;
}

export function loadSavedPresets(kind: SavedPresetKind): string[] {
  const { key, type, id } = SAVED_PRESETS[kind];
  const raw = localStorage.getItem(key);
  if (raw === null) return [];
  let record: unknown;
  try {
    record = JSON.parse(raw);
  } catch {
    localStorage.removeItem(key);
    return [];
  }
  if (!isRecord(record) || record.version !== VERSION || !isStrings(record.documents)) {
    localStorage.removeItem(key);
    return [];
  }
  const names = new Set<string>();
  const kept: string[] = [];
  let skipped = 0;
  for (const text of record.documents) {
    try {
      const document: unknown = JSON.parse(text);
      if (
        !isRecord(document) ||
        (document.type !== undefined && document.type !== type) ||
        document.from !== "User" ||
        typeof document.name !== "string" ||
        document.name === "" ||
        names.has(document.name) ||
        document.name !== (Array.isArray(document[id]) ? document[id][0] : document[id]) ||
        typeof document.inherits !== "string" ||
        document.inherits === document.name ||
        typeof document.version !== "string" ||
        !/^\d+(?:\.\d+){1,3}(?:[-+][\w.+-]+)?$/.test(document.version) ||
        !Object.values(document).every((value) => typeof value === "string" || isStrings(value))
      ) {
        skipped += 1;
        continue;
      }
      names.add(document.name);
      kept.push(text);
    } catch {
      skipped += 1;
    }
  }
  if (skipped > 0) {
    savedPresetNotice = `${skipped} stored ${kind} preset ${skipped === 1 ? "document was" : "documents were"} skipped.`;
  }
  return kept;
}

export function savePresetDocuments(kind: SavedPresetKind, documents: readonly string[]) {
  const { key } = SAVED_PRESETS[kind];
  const userDocuments: string[] = [];
  const names = new Set<string>();
  for (const text of documents) {
    try {
      const document = JSON.parse(text) as { from?: unknown; name?: unknown };
      if (document.from !== "User") continue;
      userDocuments.push(text);
      if (typeof document.name === "string") names.add(document.name);
    } catch {
      userDocuments.push(text);
    }
  }
  try {
    const existing: unknown = JSON.parse(localStorage.getItem(key) ?? "null");
    if (isRecord(existing) && existing.version === VERSION && isStrings(existing.documents)) {
      for (const text of existing.documents) {
        try {
          const document = JSON.parse(text) as { from?: unknown; name?: unknown };
          if (document.from === "User" && typeof document.name === "string" && names.has(document.name)) continue;
          if (document.from === "User" && typeof document.name === "string") continue;
          userDocuments.push(text);
        } catch {
          userDocuments.push(text);
        }
      }
    }
  } catch {
    // New documents replace only an unreadable versioned record.
  }
  localStorage.setItem(key, JSON.stringify({ version: VERSION, documents: userDocuments }));
}

export function loadSavedProcesses(): string[] {
  return loadSavedPresets("process");
}

export function saveProcessDocuments(documents: readonly string[]) {
  savePresetDocuments("process", documents);
}

/** An imported preset file (MainFrame::load_config_file, MainFrame.cpp:3723-3745). */
export interface StoredImport {
  filename: string;
  bytes: Uint8Array;
}

const DB = "ares";
const IMPORTS = "presetImports";

function openDb(): Promise<IDBDatabase> {
  return new Promise((resolve, reject) => {
    const request = indexedDB.open(DB, VERSION);
    request.onupgradeneeded = () => request.result.createObjectStore(IMPORTS, { autoIncrement: true });
    request.onsuccess = () => resolve(request.result);
    request.onerror = () => reject(request.error!);
  });
}

function done(transaction: IDBTransaction): Promise<void> {
  return new Promise((resolve, reject) => {
    transaction.oncomplete = () => resolve();
    transaction.onerror = () => reject(transaction.error!);
  });
}

const isStoredImport = (value: unknown): value is { version: number } & StoredImport =>
  isRecord(value) &&
  value.version === VERSION &&
  typeof value.filename === "string" &&
  value.bytes instanceof Uint8Array;

/** Imports in import order with their keys; malformed entries are deleted. */
export async function loadImports(): Promise<{ key: IDBValidKey; file: StoredImport }[]> {
  const db = await openDb();
  const transaction = db.transaction(IMPORTS, "readwrite");
  const store = transaction.objectStore(IMPORTS);
  const entries: { key: IDBValidKey; file: StoredImport }[] = [];
  store.openCursor().onsuccess = (event) => {
    const cursor = (event.target as IDBRequest<IDBCursorWithValue | null>).result;
    if (!cursor) return;
    const value: unknown = cursor.value;
    if (isStoredImport(value))
      entries.push({ key: cursor.key, file: { filename: value.filename, bytes: value.bytes } });
    else cursor.delete();
    cursor.continue();
  };
  await done(transaction);
  db.close();
  return entries;
}

export async function saveImports(files: StoredImport[]) {
  const db = await openDb();
  const transaction = db.transaction(IMPORTS, "readwrite");
  for (const { filename, bytes } of files) transaction.objectStore(IMPORTS).add({ version: VERSION, filename, bytes });
  await done(transaction);
  db.close();
}

/** Deletes an import whose file no longer parses. */
export async function deleteImport(key: IDBValidKey) {
  const db = await openDb();
  const transaction = db.transaction(IMPORTS, "readwrite");
  transaction.objectStore(IMPORTS).delete(key);
  await done(transaction);
  db.close();
}

/** The file and printer an engine restart reopens (engineRecovery.ts). */
export interface RecoveryRecord {
  file: ModelFile;
  printer: string | null;
}

const RECOVERY_DB = "ares-recovery";
const RECOVERY = "recovery";

function openRecoveryDb(): Promise<IDBDatabase> {
  return new Promise((resolve, reject) => {
    const request = indexedDB.open(RECOVERY_DB, 1);
    request.onupgradeneeded = () => request.result.createObjectStore(RECOVERY);
    request.onsuccess = () => resolve(request.result);
    request.onerror = () => reject(request.error!);
  });
}

export async function saveRecovery(record: RecoveryRecord) {
  const db = await openRecoveryDb();
  const transaction = db.transaction(RECOVERY, "readwrite");
  transaction.objectStore(RECOVERY).put(record, 0);
  await done(transaction);
  db.close();
}

/** The recovery record, deleted in the same transaction that reads it: user files are never kept. */
export async function takeRecovery(): Promise<RecoveryRecord | undefined> {
  const db = await openRecoveryDb();
  const transaction = db.transaction(RECOVERY, "readwrite");
  const store = transaction.objectStore(RECOVERY);
  const read = store.get(0);
  store.delete(0);
  await done(transaction);
  db.close();
  return read.result as RecoveryRecord | undefined;
}
