import { PresetCatalogBase } from "./presetCatalogBase.js";
import type { AmsSyncProject, AmsSyncRequest, AmsSyncResult, FilamentSlotState } from "./amsSync.js";
import type { SliceResult, ValidationOutcome } from "./toolpaths.js";
import type {
  CompatiblePresets,
  CurrentPrinter,
  FlushData,
  GuideFilament,
  InstalledPrinters,
  OptionMap,
  PresetKind,
  PrinterModel,
  PrinterModelInfo,
  ProfileSelection,
  ProfileSliceOptions,
  Scene,
  SelectablePrinter,
} from "./types.js";
import { profilePayload } from "./workerClient.js";
import type {
  CloneFilamentPresetsRequest,
  CloneFilamentPresetsResult,
  ClonePresetsResult,
  CreatePrinterPresetsRequest,
  PrinterCreateChoices,
  PrinterCreateInput,
  PrinterPage2Choices,
  PrinterPage2Presets,
  PrinterCreateOptions,
  PrinterCreatePlan,
  CustomFilament,
  FilamentCreateChoices,
  FilamentCreateInput,
  FilamentCreatePlan,
  PresetSaveOptions,
} from "./presetCatalogTypes.js";
export type {
  CloneFilamentPresetsRequest,
  CloneFilamentPresetsResult,
  ClonePresetsResult,
  CreatePrinterPresetsRequest,
  GeneratedPreset,
  PrinterCreateChoice,
  PrinterCreateChoices,
  PrinterCreateInput,
  PrinterPage2Choices,
  PrinterPage2Model,
  PrinterPage2Presets,
  PrinterCreateOptions,
  PrinterCreatePlan,
  CustomFilament,
  FilamentBaseChoice,
  FilamentCloneRow,
  FilamentCloneRowResult,
  FilamentCreateChoices,
  FilamentCreateInput,
  FilamentCreatePlan,
  PrinterFilamentChoice,
  PrinterPresetRow,
  PresetChangeRow,
  PresetInfo,
  PresetNameCheck,
  PresetSaveOptions,
  PresetTransferResult,
  PresetUnsavedAction,
  ProjectPresetPrompt,
} from "./presetCatalogTypes.js";
import type {
  PresetChangeRow,
  PresetTransferResult,
  PresetUnsavedAction,
  ProjectPresetPrompt,
} from "./presetCatalogTypes.js";

/**
 * Preset catalog held in the slicer worker (`PresetBundle` holding semantics):
 * each vendor and import is parsed once when added, and filtering reuses the
 * loaded presets. Create with `AresSlicer.createPresetCatalog`; `free` it when
 * replaced.
 */
export class PresetCatalog extends PresetCatalogBase {
  /** The catalog's `{vendors, imports}` JSON, e.g. to open the same catalog in a helper engine. */
  async catalogJson(): Promise<string> {
    return (await this.call({ kind: "catalogJson", catalogId: this.catalogId })) as string;
  }

  /**
   * Adds one vendor `{id, index, files}` as JSON bytes, e.g. the UTF-8 of
   * `JSON.stringify(await loadVendor(id))`. Add OrcaFilamentLibrary first,
   * as `PresetBundle::load_system_presets_from_json` loads it.
   */
  async addVendor(vendorJson: Uint8Array): Promise<void> {
    await this.call({ kind: "catalogAddVendor", catalogId: this.catalogId, input: vendorJson.slice() });
  }

  /** Adds the user presets of an OrcaSlicer preset JSON or `.orca_*` archive (`PresetBundle::import_presets`). */
  async addImport(input: Uint8Array, filename: string): Promise<void> {
    await this.call({ kind: "catalogAddImport", catalogId: this.catalogId, input: input.slice(), filename });
  }

  /**
   * Selectable processes and filaments compatible with the `printer` preset,
   * and filaments also with the `process` preset when given
   * (`Preset::is_compatible_with_printer` / `is_compatible_with_print`).
   * Presets whose parent is not loaded are left out and listed in
   * `missing_parents`. Rejects when the selected printer or process is not
   * in the catalog or is missing a parent.
   */
  async filterCompatible(printer: string, process?: string): Promise<CompatiblePresets> {
    return (await this.call({
      kind: "catalogFilter",
      catalogId: this.catalogId,
      printer,
      process,
    })) as CompatiblePresets;
  }

  /**
   * Printers a printer combo lists, in collection order with the vendors'
   * printers first and imported ones (`vendor` "user") last. Printers with
   * `instantiation` "false" or an unloaded parent are left out
   * (`PresetComboBoxes.cpp:1170-1186`).
   */
  async printers(): Promise<SelectablePrinter[]> {
    return (await this.call({ kind: "catalogPrinters", catalogId: this.catalogId })) as SelectablePrinter[];
  }

  /**
   * The system printer models the plater printer combo lists instead of their
   * presets, each once (`PresetComboBoxes.cpp:1238-1251`). Imported printers
   * are not models; `printers()` lists them by name.
   */
  async printerModels(): Promise<PrinterModel[]> {
    return (await this.call({ kind: "catalogPrinterModels", catalogId: this.catalogId })) as PrinterModel[];
  }

  /**
   * The printer preset a selected printer `model` stands for
   * (`PresetBundle::get_similar_printer_preset`), preferring the preset like
   * `current` with `variant` (empty: `current`'s variant). `null` when no
   * printer has the model, or when `model` is empty and `current` is not in
   * the catalog.
   */
  async similarPrinterPreset(model: string, variant: string, current: CurrentPrinter): Promise<string | null> {
    return (await this.call({
      kind: "catalogSimilarPrinter",
      catalogId: this.catalogId,
      model,
      variant,
      current,
    })) as string | null;
  }

  /** `PresetBundle::printer_preset_variant`: the variant the printer stands for. */
  async printerPresetVariant(name: string): Promise<string | null> {
    return (await this.call({
      kind: "catalogPrinterPresetVariant",
      catalogId: this.catalogId,
      name,
    })) as string | null;
  }

  /** `PresetBundle::get_printer_preset_of_variant`: the preset a nozzle pick switches to. */
  async printerPresetOfVariant(variant: string, current: CurrentPrinter): Promise<string | null> {
    return (await this.call({
      kind: "catalogPrinterPresetOfVariant",
      catalogId: this.catalogId,
      variant,
      current,
    })) as string | null;
  }

  async replaceImport(input: Uint8Array, filename: string): Promise<void> {
    await this.call({
      kind: "catalogReplaceImport",
      catalogId: this.catalogId,
      input: input.slice(),
      filename,
    });
  }

  async presetDirtyOptions(
    kind: PresetKind,
    name: string,
    edits: Record<string, string | string[]>,
    deep = true,
    extrudersCount?: number,
  ): Promise<string[]> {
    return (await this.call({
      kind: "catalogPresetDirtyOptions",
      catalogId: this.catalogId,
      presetKind: kind,
      name,
      edits: JSON.stringify(edits),
      deep,
      extrudersCount,
    })) as string[];
  }

  async presetSaveAs(
    kind: PresetKind,
    source: string,
    name: string,
    edits: Record<string, string | string[]>,
    options: PresetSaveOptions = {},
  ): Promise<Uint8Array<ArrayBuffer>> {
    return (await this.call({
      kind: "catalogPresetSaveAs",
      catalogId: this.catalogId,
      presetKind: kind,
      source,
      name,
      edits: JSON.stringify(edits),
      options: JSON.stringify(options),
    })) as Uint8Array<ArrayBuffer>;
  }

  async presetChangeRows(
    kind: PresetKind,
    name: string,
    edits: Record<string, string | string[]>,
  ): Promise<PresetChangeRow[]> {
    return (await this.call({
      kind: "catalogPresetChangeRows",
      catalogId: this.catalogId,
      presetKind: kind,
      name,
      edits: JSON.stringify(edits),
    })) as PresetChangeRow[];
  }

  async presetTransfer(
    kind: PresetKind,
    name: string,
    edits: Record<string, string | string[]>,
    target: {
      name: string;
      selected?: string[] | null;
      switch?: "own" | "process" | "printer";
      oldPrinter?: string | null;
      newPrinter?: string | null;
    },
  ): Promise<PresetTransferResult> {
    return (await this.call({
      kind: "catalogPresetTransfer",
      catalogId: this.catalogId,
      presetKind: kind,
      name,
      edits: JSON.stringify(edits),
      target: JSON.stringify(target),
    })) as PresetTransferResult;
  }

  async presetSavedConfig(
    kind: PresetKind,
    name: string,
    edits: Record<string, string | string[]>,
    selected: string[],
  ): Promise<OptionMap> {
    return (await this.call({
      kind: "catalogPresetSavedConfig",
      catalogId: this.catalogId,
      presetKind: kind,
      name,
      edits: JSON.stringify(edits),
      selected: JSON.stringify(selected),
    })) as OptionMap;
  }

  async presetKeepConfig(
    kind: PresetKind,
    name: string,
    edits: Record<string, string | string[]>,
    selected: string[] | null,
  ): Promise<OptionMap> {
    return (await this.call({
      kind: "catalogPresetKeepConfig",
      catalogId: this.catalogId,
      presetKind: kind,
      name,
      edits: JSON.stringify(edits),
      selected: JSON.stringify(selected),
    })) as OptionMap;
  }

  async projectPresetPrompt(
    leave: "newproject" | "openproject" | "close",
    projectSaved: boolean,
  ): Promise<ProjectPresetPrompt | null> {
    return (await this.call({
      kind: "catalogProjectPresetPrompt",
      catalogId: this.catalogId,
      leave,
      projectSaved,
    })) as ProjectPresetPrompt | null;
  }

  async rememberedPresetAction(
    value: number | null,
    actions: PresetUnsavedAction[],
  ): Promise<PresetUnsavedAction | null> {
    return (await this.call({
      kind: "catalogRememberedPresetAction",
      catalogId: this.catalogId,
      value: value ?? undefined,
      actions,
    })) as PresetUnsavedAction | null;
  }

  async saveNeedsNameDialog(info: { system: boolean; default: boolean; from_bundle: boolean }): Promise<boolean> {
    return (await this.call({
      kind: "catalogSaveNeedsNameDialog",
      catalogId: this.catalogId,
      info: JSON.stringify(info),
    })) as boolean;
  }

  async unsavedHeader(name: string, transfer: boolean): Promise<string> {
    return (await this.call({
      kind: "catalogUnsavedHeader",
      catalogId: this.catalogId,
      name,
      transfer,
    })) as string;
  }

  async processConfig(name: string): Promise<OptionMap> {
    return (await this.call({ kind: "catalogProcessConfig", catalogId: this.catalogId, name })) as OptionMap;
  }

  async processNameTaken(name: string): Promise<boolean> {
    return (await this.call({ kind: "catalogProcessNameTaken", catalogId: this.catalogId, name })) as boolean;
  }

  async processDirtyOptions(name: string, edits: Record<string, string | string[]>): Promise<string[]> {
    return (await this.call({
      kind: "catalogProcessDirtyOptions",
      catalogId: this.catalogId,
      name,
      edits: JSON.stringify(edits),
    })) as string[];
  }

  async processSaveAs(
    source: string,
    name: string,
    edits: Record<string, string | string[]>,
    options: PresetSaveOptions = {},
  ): Promise<Uint8Array<ArrayBuffer>> {
    return (await this.call({
      kind: "catalogProcessSaveAs",
      catalogId: this.catalogId,
      source,
      name,
      edits: JSON.stringify(edits),
      options: JSON.stringify(options),
    })) as Uint8Array<ArrayBuffer>;
  }

  /** Vendor, unsupported bed types, default materials and nozzle diameters of a `printer_model`. */
  async printerModelInfo(model: string): Promise<PrinterModelInfo> {
    return (await this.call({
      kind: "catalogPrinterModelInfo",
      catalogId: this.catalogId,
      model,
    })) as PrinterModelInfo;
  }

  /**
   * The installed filament set (AppConfig `filaments` section) after
   * `PresetBundle::load_installed_filaments` seeds it with the default
   * materials of printers no installed filament is compatible with, sorted.
   */
  async installedFilaments(installed: string[]): Promise<string[]> {
    return (await this.call({ kind: "catalogInstalledFilaments", catalogId: this.catalogId, installed })) as string[];
  }

  /**
   * The filament of each slot after `PresetBundle::update_compatible(Always)`: a compatible
   * filament stays, a missing or incompatible one takes the best compatible visible preset, or
   * "" when there is none. System filaments are visible when `installed` names them.
   */
  async selectCompatibleFilaments(
    printer: string,
    process: string | undefined,
    filaments: string[],
    installed: string[],
  ): Promise<string[]> {
    return (await this.call({
      kind: "catalogSelectCompatibleFilaments",
      catalogId: this.catalogId,
      printer,
      process,
      filaments,
      installed,
    })) as string[];
  }

  /** Return the synchronized project slots and install requests without changing the catalog. */
  async syncAmsList(request: AmsSyncRequest): Promise<AmsSyncResult> {
    return (await this.call({ kind: "catalogSyncAmsList", catalogId: this.catalogId, request })) as AmsSyncResult;
  }

  /** Decode a Hub printer/materials document, build its trays, and sync them against project state. */
  async syncHubAmsList(printerJson: string, project: AmsSyncProject): Promise<AmsSyncResult> {
    return (await this.call({
      kind: "catalogSyncHubAmsList",
      catalogId: this.catalogId,
      printerJson,
      project,
    })) as AmsSyncResult;
  }

  /** PresetBundle hardware minimum, last-preset padding, and per-nozzle flush layout. */
  async normalizeFilamentSlots(
    printer: string,
    state: Partial<FilamentSlotState> & { filaments: string[] },
  ): Promise<FilamentSlotState> {
    return (await this.call({
      kind: "catalogNormalizeFilamentSlots",
      catalogId: this.catalogId,
      printer,
      state,
    })) as FilamentSlotState;
  }

  /**
   * Sets the `AppConfig` vendors section. `printers`, `printerModels` and `installedFilaments`
   * then hide the system printers `Preset::set_visible_from_appconfig` hides; without it every
   * printer is listed.
   */
  async setInstalledPrinters(installed: InstalledPrinters): Promise<void> {
    await this.call({ kind: "catalogSetInstalledPrinters", catalogId: this.catalogId, installed });
  }

  /**
   * The first system printer of `model` with `variant` (any variant when empty), visible or not
   * (`PrinterPresetCollection::find_system_preset_by_model_and_variant`).
   */
  async systemPrinter(model: string, variant: string): Promise<string | null> {
    return (await this.call({ kind: "catalogSystemPrinter", catalogId: this.catalogId, model, variant })) as
      string | null;
  }

  /**
   * The process a selection of `printer` holds (`PresetBundle::update_compatible` with `Always`):
   * `current` while it is compatible, else the compatible process that best matches its alias,
   * the printer's `default_print_profile` and its layer height; null when none is compatible.
   */
  async compatiblePrint(printer: string, current?: string): Promise<string | null> {
    return (await this.call({ kind: "catalogCompatiblePrint", catalogId: this.catalogId, printer, current })) as
      string | null;
  }

  /** The loaded system filaments in name order with the printers they are compatible with, for the setup guide. */
  async guideFilaments(): Promise<GuideFilament[]> {
    return (await this.call({ kind: "catalogGuideFilaments", catalogId: this.catalogId })) as GuideFilament[];
  }

  /** Loads and pads this catalog's presets once in the worker (`PresetBundle::load_presets`). */
  async loadPresetBundle(): Promise<void> {
    await this.call({ kind: "loadPresetBundle", catalog: this.catalogId });
  }

  /** Checks a model with selected presets like `Print::validate` without slicing it. */
  async validateWithProfiles(
    input: Uint8Array,
    filename: string,
    selection: ProfileSelection,
    options: ProfileSliceOptions,
    allowMixTemp = false,
  ): Promise<ValidationOutcome> {
    return (await this.call({
      kind: "validateWithProfiles",
      ...profilePayload(input, filename, this.catalogId, selection, { ...options, allow_mix_temp: allowMixTemp }),
    })) as ValidationOutcome;
  }

  /** Slices a model with selected presets reusing this catalog handle directly in the worker. */
  async sliceWithProfiles(
    input: Uint8Array,
    filename: string,
    selection: ProfileSelection,
    options: ProfileSliceOptions,
  ): Promise<SliceResult> {
    return (await this.call({
      kind: "sliceWithProfiles",
      ...profilePayload(input, filename, this.catalogId, selection, options),
    })) as SliceResult;
  }

  /** Composes the effective settings of selected presets reusing this catalog handle directly in the worker. */
  async profileSettings(
    input: Uint8Array,
    filename: string,
    selection: ProfileSelection,
    options: ProfileSliceOptions,
  ): Promise<OptionMap> {
    return (await this.call({
      kind: "profileSettings",
      ...profilePayload(input, filename, this.catalogId, selection, options),
    })) as OptionMap;
  }

  /** Places a model with selected presets reusing this catalog handle directly in the worker. */
  async placementScene(
    input: Uint8Array,
    filename: string,
    selection: ProfileSelection,
    options: ProfileSliceOptions,
  ): Promise<Scene> {
    return (await this.call({
      kind: "placementScene",
      ...profilePayload(input, filename, this.catalogId, selection, options),
    })) as Scene;
  }

  /**
   * The selection's flush keys after `auto_calc_flushing_volumes` (Plater.cpp:6988-7026) with no model loaded:
   * the 1-based `slots`' transitions, or every slot's without a list.
   */
  async recalculateFlushingVolumes(
    selection: ProfileSelection,
    options: ProfileSliceOptions,
    slots?: number[],
  ): Promise<FlushData> {
    return (await this.call({
      kind: "recalculateFlushingVolumes",
      catalogId: this.catalogId,
      selection: JSON.stringify(selection),
      options: JSON.stringify(options),
      slots,
    })) as FlushData;
  }

  async filamentCreateChoices(filamentType: string, installed: string[] = []): Promise<FilamentCreateChoices> {
    return (await this.call({
      kind: "catalogFilamentCreateChoices",
      catalogId: this.catalogId,
      filamentType,
      installed,
    })) as FilamentCreateChoices;
  }

  async customFilaments(): Promise<CustomFilament[]> {
    return (await this.call({ kind: "catalogCustomFilaments", catalogId: this.catalogId })) as CustomFilament[];
  }

  async filamentCreatePlan(input: FilamentCreateInput): Promise<FilamentCreatePlan> {
    return (await this.call({
      kind: "catalogFilamentCreatePlan",
      catalogId: this.catalogId,
      request: JSON.stringify(input),
    })) as FilamentCreatePlan;
  }

  async filamentCreateId(presetName: string, tableJson: string, timestamp: string): Promise<string> {
    const first = (await this.call({
      kind: "catalogFilamentCreateId",
      catalogId: this.catalogId,
      presetName,
      tableJson,
    })) as string | null;
    if (first) return first;
    const second = (await this.call({
      kind: "catalogFilamentCreateId",
      catalogId: this.catalogId,
      presetName,
      tableJson,
      timestamp,
    })) as string | null;
    if (!second) throw new Error("Could not allocate a unique filament id.");
    return second;
  }

  async printerCreateOptions(): Promise<PrinterCreateOptions> {
    return (await this.call({
      kind: "catalogPrinterCreateOptions",
      catalogId: this.catalogId,
    })) as PrinterCreateOptions;
  }

  async printerCreateChoices(): Promise<PrinterCreateChoices> {
    return (await this.call({
      kind: "catalogPrinterCreateChoices",
      catalogId: this.catalogId,
    })) as PrinterCreateChoices;
  }

  async printerPage2Choices(
    vendor: string | null,
    selectedPrinter: string | null,
    nozzle: number,
  ): Promise<PrinterPage2Choices> {
    return (await this.call({
      kind: "catalogPrinterPage2Choices",
      catalogId: this.catalogId,
      vendor,
      selectedPrinter,
      nozzle,
    })) as PrinterPage2Choices;
  }

  async printerPage2Presets(basePrinter: string | null, template: boolean): Promise<PrinterPage2Presets> {
    return (await this.call({
      kind: "catalogPrinterPage2Presets",
      catalogId: this.catalogId,
      basePrinter,
      template,
    })) as PrinterPage2Presets;
  }

  async printerCreateNameExists(printerName: string): Promise<boolean> {
    return (await this.call({
      kind: "catalogPrinterCreateNameExists",
      catalogId: this.catalogId,
      printerName,
    })) as boolean;
  }

  async printerCreateMessage(kind: string, failures: string[] = []): Promise<string> {
    return (await this.call({
      kind: "catalogPrinterCreateMessage",
      catalogId: this.catalogId,
      messageKind: kind,
      failures: JSON.stringify(failures),
    })) as string;
  }

  async printerCreatePlan(input: PrinterCreateInput): Promise<PrinterCreatePlan> {
    return (await this.call({
      kind: "catalogPrinterCreatePlan",
      catalogId: this.catalogId,
      request: JSON.stringify(input),
    })) as PrinterCreatePlan;
  }

  async createPrinterPresets(request: CreatePrinterPresetsRequest): Promise<ClonePresetsResult> {
    return (await this.call({
      kind: "catalogCreatePrinterPresets",
      catalogId: this.catalogId,
      request: JSON.stringify(request),
    })) as ClonePresetsResult;
  }

  async cloneFilamentPresets(request: CloneFilamentPresetsRequest): Promise<CloneFilamentPresetsResult> {
    return (await this.call({
      kind: "catalogCloneFilamentPresets",
      catalogId: this.catalogId,
      request: JSON.stringify(request),
    })) as CloneFilamentPresetsResult;
  }

  /** Releases the worker's catalog. */
  async free(): Promise<void> {
    await this.call({ kind: "catalogFree", catalogId: this.catalogId });
  }
}
