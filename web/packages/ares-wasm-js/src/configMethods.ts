import type { PrintConfigDef } from "./configDef.js";
import type { ConfigRulesRequest, ConfigRulesResult } from "./configRules.js";
import type { SettingsSearchMatch } from "./settingsSearch.js";
import type { ProcessExtruderSwitch, ProcessExtruderSwitchInput } from "./extruderSwitch.js";
import type { ImexModeTable, ImexModeTableAction, ImexModeTableInput, ImexModeTableUpdate } from "./imexModeTable.js";
import type { NozzleCountState } from "./nozzleCount.js";
import type { PurgeModeState } from "./purgeMode.js";
import type {
  ConfigValue,
  CustomGcodeInsertion,
  CustomGcodePlaceholderNode,
  CustomGcodeWarning,
  OptionMap,
  OptionScopes,
} from "./types.js";
import { type ViewerChannel, ViewerMethods } from "./viewerMethods.js";

/** Option metadata and option value calls of `AresSlicer`. */
export class ConfigMethods extends ViewerMethods {
  readonly #client: ViewerChannel;

  protected constructor(client: ViewerChannel) {
    super(client);
    this.#client = client;
  }

  /** `PrintConfigDef` option metadata (labels, units, enums, ranges, modes) for settings UIs. */
  printConfigDef(): Promise<PrintConfigDef> {
    return this.#client.call({ kind: "printConfigDef" });
  }

  /** GUI settings search (Search.cpp/fts_fuzzy_match.h) over the catalog JSON built from config defs + layouts. */
  searchSettings(catalogJson: string, query: string, mode: string, optionKind = "all"): Promise<SettingsSearchMatch[]> {
    return this.#client.call({ kind: "settingsSearch", catalogJson, query, mode, optionKind });
  }

  /** Object tab, part tab and height range tab key scopes (`TabPrintModel::has_key`). */
  optionScopes(): Promise<OptionScopes> {
    return this.#client.call({ kind: "optionScopes" });
  }

  /** `Preset::get_default_bed_type`, with an inherited hint and resolved catalog model ID. */
  resolveDefaultBedType(hint: string, modelId: string): Promise<string> {
    return this.#client.call({ kind: "resolveDefaultBedType", hint, modelId });
  }

  /** Purge mode visibility for printer options without a plater session (Tab.cpp:6491–6510). */
  printerPurgeMode(printer: OptionMap): Promise<PurgeModeState> {
    return this.#client.call({
      kind: "printerPurgeMode",
      printer: JSON.stringify(printer),
    });
  }

  /** The extruder cards of printer options without a plater session: freshly seeded stats. */
  printerNozzleCount(printer: OptionMap, volumeTypes: readonly string[]): Promise<NozzleCountState> {
    return this.#client.call({
      kind: "printerNozzleCount",
      printer: JSON.stringify(printer),
      volumeTypes: JSON.stringify(volumeTypes),
    });
  }

  /** The placeholder tree of one G-code key without `Presets` (`EditGCodeDialog.cpp:181-271`). */
  customGcodePlaceholders(key: string): Promise<CustomGcodePlaceholderNode[]> {
    return this.#client.call({ kind: "customGcodePlaceholders", key });
  }

  /** Placeholder nodes of normal option keys from `print_config_def`, plus OtherPresets. */
  customGcodeOptionPlaceholders(keys: readonly string[]): Promise<CustomGcodePlaceholderNode[]> {
    return this.#client.call({ kind: "customGcodeOptionPlaceholders", keys: JSON.stringify(keys) });
  }

  /** The sorted option keys of one preset kind (`process`, `filament`, `machine`). */
  customGcodePresetOptionKeys(kind: "process" | "filament" | "machine"): Promise<string[]> {
    return this.#client.call({ kind: "customGcodePresetOptionKeys", presetKind: kind });
  }

  /** The option keys in `FullPrintConfig::defaults()`; the preset tree starts its `full_config` from them. */
  customGcodeFullConfigDefaultKeys(): Promise<string[]> {
    return this.#client.call({ kind: "customGcodeFullConfigDefaultKeys" });
  }

  /** The insertion text and UTF-16 selection of one placeholder at the editor cursor. */
  insertCustomGcodePlaceholder(text: string, cursor: number, value: string): Promise<CustomGcodeInsertion> {
    return this.#client.call({ kind: "insertCustomGcodePlaceholder", text, cursor, value });
  }

  /** The reserved-keyword warning for a custom G-code value, or null. */
  customGcodeWarning(title: string, gcode: string, isBbl: boolean): Promise<CustomGcodeWarning | null> {
    return this.#client.call({ kind: "customGcodeWarning", title, gcode, isBbl });
  }

  /** `DynamicPrintConfig::get_filament_type` displayed type for one filament slot. */
  filamentTypeDisplay(config: Record<string, unknown>, slot: number): Promise<string> {
    return this.#client.call({
      kind: "filamentTypeDisplay",
      config: JSON.stringify(config),
      slot,
    });
  }

  /** The print tab's extruder switch tags and slots (Tab.cpp:8937–9097, 9279–9363). */
  processExtruderSwitch(input: ProcessExtruderSwitchInput): Promise<ProcessExtruderSwitch> {
    return this.#client.call({
      kind: "processExtruderSwitch",
      config: JSON.stringify(input),
    });
  }

  /** The finished printer settings IMEX mode table for the current/saved arrays and topology. */
  imexModeTable(input: ImexModeTableInput): Promise<ImexModeTable> {
    return this.#client.call({ kind: "imexModeTable", request: JSON.stringify(input) });
  }

  /** Applies one IMEX mode table action and returns the rebuilt table and removed mode names. */
  imexModeTableAction(table: ImexModeTable, action: ImexModeTableAction): Promise<ImexModeTableUpdate> {
    return this.#client.call({
      kind: "imexModeTableAction",
      table: JSON.stringify(table),
      action: JSON.stringify(action),
    });
  }

  /** Field states and change outcome of the OrcaSlicer 2.5.5 `ConfigManipulation` rules. */
  evaluateConfigRules(request: ConfigRulesRequest): Promise<ConfigRulesResult> {
    return this.#client.call({
      kind: "configRules",
      request: JSON.stringify(request),
    });
  }

  /** Printer option keys the rules and printer panel read (owned by the core key list). */
  configRulePrinterKeys(): Promise<string[]> {
    return this.#client.call({ kind: "configRulePrinterKeys" });
  }

  /** Plate filament selectors and their defaults (owned by the core key list). */
  configRulePlateFilamentSelectors(): Promise<{ key: string; defaultValue: number }[]> {
    return this.#client.call({ kind: "configRulePlateFilamentSelectors" });
  }

  /**
   * Decodes `[key, serialized]` entries, each a value in `ConfigOption::serialize()` form as
   * 3MF projects and presets store it (e.g. `"1"` for a bool, `"0x0"` for a point), into typed
   * values in one round trip. A vector key decodes its comma-joined elements to an array.
   * Rejects on an unknown key or a malformed value, naming the entry.
   */
  decodeConfigValues(entries: readonly (readonly [key: string, serialized: string])[]): Promise<ConfigValue[]> {
    return this.#client.call({
      kind: "decodeConfigValues",
      entries: entries.map(([key, value]) => [key, value]),
    });
  }

  /**
   * The inverse of {@link decodeConfigValues}: encodes `[key, value]` entries, typed values in the
   * shape `decodeConfigValues` returns, into `ConfigOption::serialize()` strings in one round trip.
   * Rejects on an unknown key or a value of the wrong shape, naming the entry.
   */
  encodeConfigValues(entries: readonly (readonly [key: string, value: ConfigValue])[]): Promise<string[]> {
    return this.#client.call({
      kind: "encodeConfigValues",
      entries: entries.map(([key, value]) => [key, value]),
    });
  }
}
