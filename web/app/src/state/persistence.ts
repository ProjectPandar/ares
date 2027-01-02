/**
 * Browser-only AppConfig: the selections and preferences OrcaSlicer keeps in its
 * app config (PresetBundle::export_selections, PresetBundle.cpp:2917-2980), in one
 * versioned localStorage record, and the imported preset files in IndexedDB. A
 * record or import entry that does not match its schema is deleted.
 */
import type { CadImportOptions, InstalledPrinters, MixedSlots } from "@ares-slicer/wasm";
import { cleanPreferencesConfig, type PreferencesConfig } from "./preferences";
import { cleanShortcutOverrides } from "../shortcuts/overrides";
import type { Theme, ViewMode } from "./store";
import { cleanSpeedDialConfig, isSpeedDialConfig, type SpeedDialConfig } from "../speedDial/config";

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
  /** `filament_is_mixed` and the `filament_mixed_*` keys (v2.5.5, PresetBundle.cpp:4527-4560); absent without a mixed slot. */
  filamentMixed?: MixedSlots;
}

export interface StoredConfig {
  theme: Theme;
  /** `user_mode` (GUI_App.cpp:7775-7802). */
  mode: ViewMode;
  /** `developer_mode` (GUI_App.cpp:8904). */
  developerMode?: boolean;
  /** `show_gcode_window` (AppConfig.cpp:301-302). */
  gcodeWindow: boolean;
  /** Wired Preferences dialog values in AppConfig; missing keys use `DEFAULT_PREFERENCES`. */
  preferences?: Partial<PreferencesConfig>;
  /** AppConfig `[shortcuts]` overrides by config key; absent key = default, `none` = unbound. */
  shortcuts?: Partial<Record<string, string>>;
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
  /** `use_inches` (`AppConfig.cpp:210-211`); also the Measure and Assemble tools' unit (`StoredConfig.useInches`). */
  useInches?: boolean;
  /** `show_center_of_mass` (`AppConfig.cpp:427-428`), default false. */
  showCenterOfMass?: boolean;
  /** `show_outline` (`AppConfig.cpp:413-414`), default false. */
  showOutline?: boolean;
  /** `show_overhang` (`AppConfig.cpp:424-425`), default false. */
  showOverhang?: boolean;
  /** `opengl_realistic_mode` (`AppConfig.cpp:335-336`), default false. */
  realisticView?: boolean;
  /** `show_labels` (`AppConfig.cpp:419-420`), default false. */
  showLabels?: boolean;
  /** `use_perspective_camera` (`AppConfig.cpp:262-263`), default true. */
  usePerspectiveCamera?: boolean;
  /** `auto_perspective` (`AppConfig.cpp:265-266`), default false. */
  autoPerspective?: boolean;
  show3dNavigator?: boolean;
  showCanvasZoomButton?: boolean;
  showPlateGridlines?: boolean;
  focusMode?: boolean;
  showAxes?: boolean;
  /** `primitive_size` per shape: space separated values (`GUI_ObjectList.cpp:2566-2582,2600-2601`). */
  primitiveSize?: Record<string, string>;
  /** `enable_primitive_size_dialog`, seeded true (`AppConfig.cpp:708-710`). */
  enablePrimitiveSizeDialog?: boolean;
  /** `last_print_action` (`MainFrame.cpp:2196-2209,2293`), one of the Output action keys. */
  lastPrintAction?: string;
  /** `save_project_choise` (`"yes"`/`"no"`): the remembered answer of `close_with_confirm`. */
  saveProjectChoice?: "yes" | "no";
  /** The Pandar Hub of the Cloud menu; absent until a first sign-in. */
  cloud?: CloudConfig;
  /** `no_warn_mixed_sublayer_variable_layer` (ConfigManipulation.cpp:675). */
  noWarnMixedSublayerVariableLayer?: boolean;
  /** `save_preset_choise` (1 Transfer, 2 Discard, 3 Save). */
  savePresetChoice?: number;
  /** Speed Dial section (`speed_dial`): enabled, recent count, favourites, frecency stats, footer fold. */
  speedDial?: SpeedDialConfig;
}

const DEFAULTS: StoredConfig = {
  theme: "dark",
  // OrcaSlicer starts in simple mode (GUI_App::get_saved_mode).
  mode: "simple",
  developerMode: false,
  gcodeWindow: true,
  installedPrinters: {},
  printer: null,
  printers: {},
  installedFilaments: [],
  nozzleVolumeTypes: {},
  // AppConfig.cpp:456-457.
  preferredFilamentMapMode: "Auto For Flush",
  useInches: false,
  usePerspectiveCamera: true,
  autoPerspective: false,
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
    [value.flushVolumesMatrix, value.flushVolumesVector, value.flushMultiplier].every(isOptionalNumbers) &&
    (value.filamentMixed === undefined || isMixedSlots(value.filamentMixed))
  );
}

function isMixedSlots(value: unknown): value is MixedSlots {
  return (
    isRecord(value) &&
    Object.values(value).every(
      (slots) => isStrings(slots) || (Array.isArray(slots) && slots.every((flag) => typeof flag === "boolean")),
    )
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
    (value.developerMode === undefined || typeof value.developerMode === "boolean") &&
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
    (value.useInches === undefined || typeof value.useInches === "boolean") &&
    (value.showCenterOfMass === undefined || typeof value.showCenterOfMass === "boolean") &&
    [
      value.show3dNavigator,
      value.showCanvasZoomButton,
      value.showOutline,
      value.showOverhang,
      value.realisticView,
      value.showLabels,
      value.showPlateGridlines,
      value.focusMode,
      value.usePerspectiveCamera,
      value.autoPerspective,
    ].every((v) => v === undefined || typeof v === "boolean") &&
    (value.showAxes === undefined || typeof value.showAxes === "boolean") &&
    (value.primitiveSize === undefined ||
      (isRecord(value.primitiveSize) &&
        Object.values(value.primitiveSize).every((item) => typeof item === "string"))) &&
    (value.enablePrimitiveSizeDialog === undefined || typeof value.enablePrimitiveSizeDialog === "boolean") &&
    (value.lastPrintAction === undefined || typeof value.lastPrintAction === "string") &&
    (value.saveProjectChoice === undefined || value.saveProjectChoice === "yes" || value.saveProjectChoice === "no") &&
    (value.shortcuts === undefined ||
      (isRecord(value.shortcuts) && Object.values(value.shortcuts).every((item) => typeof item === "string"))) &&
    (value.cloud === undefined || isCloudConfig(value.cloud)) &&
    (value.noWarnMixedSublayerVariableLayer === undefined ||
      typeof value.noWarnMixedSublayerVariableLayer === "boolean") &&
    (value.savePresetChoice === undefined || [1, 2, 3].includes(value.savePresetChoice as number)) &&
    (value.speedDial === undefined || isSpeedDialConfig(value.speedDial))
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
      if ("preferences" in config) config.preferences = cleanPreferencesConfig(config.preferences);
      if ("shortcuts" in config) config.shortcuts = cleanShortcutOverrides(config.shortcuts);
      if ("speedDial" in config) config.speedDial = cleanSpeedDialConfig(config.speedDial);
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

/** The one read of the `keep_painting` preference (`AppConfig::get_bool`; missing is off). */
export function keepPaintingAfterMeshChange(): boolean {
  return storedConfig.preferences?.keepPainting ?? false;
}

export function saveConfig(patch: Partial<StoredConfig>) {
  localStorage.setItem(CONFIG_KEY, JSON.stringify({ version: VERSION, ...storedConfig, ...patch }));
  Object.assign(storedConfig, patch);
}
function clearStoredConfigKey(key: string) {
  const record = storedConfig as unknown as Record<string, unknown>;
  delete record[key];
  localStorage.setItem(CONFIG_KEY, JSON.stringify({ version: VERSION, ...record }));
}

/** Preferences Clear my choice on... buttons (Preferences.cpp:1975-1990). */
export function clearSavePresetChoice() {
  clearStoredConfigKey("savePresetChoice");
}

export function clearSaveProjectChoice() {
  clearStoredConfigKey("saveProjectChoice");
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

export type { RecoveryRecord, StoredImport } from "./persistenceDb";
export { deleteImport, loadImports, putImport, saveImports, saveRecovery, takeRecovery } from "./persistenceDb";
