import { PresetCatalog } from "./wasm/ares_wasm.js";
import type { WorkerRequest } from "./protocol.js";

/** Cached handle for the most recent raw `catalogJson` string caller (reused across repeated calls). */
let cachedJsonCatalog: { json: string; handle: PresetCatalog } | undefined;

/** Returns the worker's open WASM `PresetCatalog` handle for `catalogId`. */
export function catalogFor(catalogId: number, catalogs: Map<number, PresetCatalog>): PresetCatalog {
  const catalog = catalogs.get(catalogId);
  if (!catalog) throw new Error("Preset catalog is closed");
  return catalog;
}

/** Returns the worker's WASM `PresetCatalog` handle for a `catalogId` or a cached `catalogJson` string. */
export function catalogHandleFor(source: string | number, catalogs: Map<number, PresetCatalog>): PresetCatalog {
  if (typeof source === "number") return catalogFor(source, catalogs);
  if (cachedJsonCatalog?.json === source) return cachedJsonCatalog.handle;
  const handle = PresetCatalog.fromJson(source);
  cachedJsonCatalog?.handle.free();
  cachedJsonCatalog = { json: source, handle };
  return handle;
}

export type CatalogRequest = Extract<
  WorkerRequest,
  {
    kind:
      | "catalogCreate"
      | "catalogAddVendor"
      | "catalogAddImport"
      | "catalogFilter"
      | "catalogPrinters"
      | "catalogPrinterModels"
      | "catalogSimilarPrinter"
      | "catalogPrinterPresetVariant"
      | "catalogPrinterPresetOfVariant"
      | "catalogPresetValues"
      | "catalogFilamentCreateChoices"
      | "catalogFilamentCreatePlan"
      | "catalogFilamentCreateId"
      | "catalogCloneFilamentPresets"
      | "catalogCustomFilaments"
      | "catalogProcessConfig"
      | "catalogProcessNameTaken"
      | "catalogProcessDirtyOptions"
      | "catalogProcessSaveAs"
      | "catalogPresetConfig"
      | "catalogPresetNameTaken"
      | "catalogPresetDirtyOptions"
      | "catalogPresetSaveAs"
      | "catalogPresetChangeRows"
      | "catalogPresetCompare"
      | "catalogPresetTransferOptions"
      | "catalogPresetSyncRows"
      | "catalogPresetSyncApply"
      | "catalogPresetNames"
      | "catalogPresetTransfer"
      | "catalogPresetSavedConfig"
      | "catalogPresetKeepConfig"
      | "catalogProjectPresetPrompt"
      | "catalogRememberedPresetAction"
      | "catalogSaveNeedsNameDialog"
      | "catalogUnsavedHeader"
      | "catalogPresetCheckName"
      | "catalogPresetInfo"
      | "catalogPresetCanDelete"
      | "catalogDeletePreset"
      | "catalogPresetDeletePrompt"
      | "catalogPresetDeleteReplacement"
      | "catalogPresetUserPresetsForPrinter"
      | "catalogPresetTemperatureWarning"
      | "catalogBedAssets"
      | "catalogPresetExportChoices"
      | "catalogExportPresetBundle"
      | "catalogReplaceImport"
      | "catalogPrinterModelInfo"
      | "catalogInstalledFilaments"
      | "catalogSelectCompatibleFilaments"
      | "catalogNormalizeFilamentSlots"
      | "catalogSyncAmsList"
      | "catalogSyncHubAmsList"
      | "catalogSetInstalledPrinters"
      | "catalogSystemPrinter"
      | "catalogCompatiblePrint"
      | "catalogGuideFilaments"
      | "catalogFree";
  }
>;

export function handleCatalog(
  request: CatalogRequest,
  catalogs: Map<number, PresetCatalog>,
): [unknown, Transferable[]] {
  if (request.kind === "catalogCreate") {
    catalogs.get(request.catalogId)?.free();
    catalogs.set(request.catalogId, new PresetCatalog());
    return [undefined, []];
  }
  if (request.kind === "catalogFree") {
    catalogs.get(request.catalogId)?.free();
    catalogs.delete(request.catalogId);
    return [undefined, []];
  }
  const catalog = catalogFor(request.catalogId, catalogs);
  switch (request.kind) {
    case "catalogAddVendor":
      catalog.addVendor(request.input);
      return [undefined, []];
    case "catalogAddImport":
      catalog.addImport(request.input, request.filename);
      return [undefined, []];
    case "catalogFilter":
      return [JSON.parse(catalog.filterCompatible(request.printer, request.process)), []];
    case "catalogPrinters":
      return [JSON.parse(catalog.printers()), []];
    case "catalogPrinterModels":
      return [JSON.parse(catalog.printerModels()), []];
    case "catalogSimilarPrinter": {
      const { model, variant, current } = request;
      return [JSON.parse(catalog.similarPrinterPreset(model, variant, current.name, current.printer_variant)), []];
    }
    case "catalogPrinterPresetVariant":
      return [JSON.parse(catalog.printerPresetVariant(request.name)), []];
    case "catalogPrinterPresetOfVariant": {
      const { variant, current } = request;
      return [JSON.parse(catalog.printerPresetOfVariant(variant, current.name, current.printer_variant)), []];
    }
    case "catalogPresetValues": {
      const { presetKind, names, keys } = request;
      return [JSON.parse(catalog.presetValues(presetKind, JSON.stringify(names), JSON.stringify(keys))), []];
    }
    case "catalogProcessConfig":
      return [JSON.parse(catalog.processConfig(request.name)), []];
    case "catalogProcessNameTaken":
      return [catalog.processNameTaken(request.name), []];
    case "catalogProcessDirtyOptions":
      return [JSON.parse(catalog.processDirtyOptions(request.name, request.edits)), []];
    case "catalogProcessSaveAs": {
      const bytes = catalog.processSaveAs(request.source, request.name, request.edits, request.options);
      return [bytes, [bytes.buffer]];
    }
    case "catalogPresetConfig":
      return [JSON.parse(catalog.presetConfig(request.presetKind, request.name)), []];
    case "catalogPresetNameTaken":
      return [catalog.presetNameTaken(request.presetKind, request.name), []];
    case "catalogPresetCheckName":
      return [
        JSON.parse(catalog.presetCheckName(request.presetKind, request.name, request.selected, request.context)),
        [],
      ];
    case "catalogFilamentCreateChoices":
      return [
        JSON.parse(catalog.filamentCreateChoices(request.filamentType, JSON.stringify(request.installed ?? []))),
        [],
      ];
    case "catalogFilamentCreatePlan":
      return [JSON.parse(catalog.filamentCreatePlan(request.request)), []];
    case "catalogFilamentCreateId":
      return [catalog.filamentCreateId(request.presetName, request.tableJson, request.timestamp), []];
    case "catalogCloneFilamentPresets":
      return [JSON.parse(catalog.cloneFilamentPresets(request.request)), []];
    case "catalogCustomFilaments":
      return [JSON.parse(catalog.customFilaments()), []];
    case "catalogPresetInfo":
      return [JSON.parse(catalog.presetInfo(request.presetKind, request.name)), []];
    case "catalogPresetCanDelete":
      return [catalog.presetCanDelete(request.presetKind, request.name), []];
    case "catalogPresetUserPresetsForPrinter":
      return [JSON.parse(catalog.presetUserPresetsForPrinter(request.printer)), []];

    case "catalogPresetDeletePrompt":
      return [JSON.parse(catalog.presetDeletePrompt(request.presetKind, request.name)), []];
    case "catalogPresetDeleteReplacement":
      return [
        JSON.parse(
          catalog.presetDeleteReplacement(request.presetKind, request.name, request.installed ?? "[]") ?? "null",
        ),
        [],
      ];
    case "catalogDeletePreset":
      return [catalog.deletePreset(request.presetKind, request.name), []];
    case "catalogPresetTemperatureWarning":
      return [catalog.presetTemperatureWarning(request.name, request.edits), []];
    case "catalogBedAssets":
      return [JSON.parse(catalog.bedAssets(request.name, request.edits, request.bedType)), []];
    case "catalogPresetExportChoices":
      return [JSON.parse(catalog.presetExportChoices()), []];
    case "catalogExportPresetBundle":
      return [
        catalog.exportPresetBundle(
          JSON.stringify(request.request),
          request.bedFiles.map((file) => file.name),
          request.bedFiles.map((file) => file.bytes),
        ),
        [],
      ];
    case "catalogReplaceImport":
      catalog.replaceImport(request.input, request.filename);
      return [undefined, []];
    case "catalogPresetDirtyOptions":
      return [
        JSON.parse(
          catalog.presetDirtyOptions(
            request.presetKind,
            request.name,
            request.edits,
            JSON.stringify({ deep: request.deep, extrudersCount: request.extrudersCount }),
          ),
        ),
        [],
      ];
    case "catalogPresetSaveAs": {
      const bytes = catalog.presetSaveAs(
        request.presetKind,
        request.source,
        request.name,
        JSON.stringify({ edits: request.edits, options: request.options }),
      );
      return [bytes, [bytes.buffer]];
    }
    case "catalogPresetChangeRows":
      return [JSON.parse(catalog.presetChangeRows(request.presetKind, request.name, request.edits)), []];
    case "catalogPresetCompare":
      return [JSON.parse(catalog.presetCompare(request.presetKind, request.left, request.right, request.edited)), []];
    case "catalogPresetSyncRows":
      return [
        JSON.parse(
          catalog.presetSyncVariantRows(
            request.presetKind,
            JSON.stringify({
              name: request.name,
              edits: request.edits,
              pageOptions: request.pageOptions,
              columns: request.columns,
            }),
          ),
        ),
        [],
      ];
    case "catalogPresetSyncApply":
      return [
        JSON.parse(
          catalog.presetSyncVariantApply(
            request.presetKind,
            JSON.stringify({
              name: request.name,
              edits: request.edits,
              columns: request.columns,
              ticked: request.ticked,
            }),
          ),
        ),
        [],
      ];
    case "catalogPresetTransferOptions":
      return [
        JSON.parse(
          catalog.presetTransferOptions(
            request.presetKind,
            JSON.stringify({
              left: request.left,
              leftEdits: request.leftEdits,
              right: request.right,
              rightEdits: request.rightEdits,
              options: JSON.parse(request.options),
            }),
          ),
        ),
        [],
      ];
    case "catalogPresetNames":
      return [JSON.parse(catalog.presetNames(request.presetKind)), []];
    case "catalogPresetTransfer":
      return [JSON.parse(catalog.presetTransfer(request.presetKind, request.name, request.edits, request.target)), []];
    case "catalogPresetSavedConfig":
      return [
        JSON.parse(catalog.presetSavedConfig(request.presetKind, request.name, request.edits, request.selected)),
        [],
      ];
    case "catalogPresetKeepConfig":
      return [
        JSON.parse(catalog.presetKeepConfig(request.presetKind, request.name, request.edits, request.selected)),
        [],
      ];
    case "catalogProjectPresetPrompt":
      return [JSON.parse(catalog.projectPresetPrompt(request.leave, request.projectSaved)), []];
    case "catalogRememberedPresetAction":
      return [JSON.parse(catalog.rememberedPresetAction(request.value, JSON.stringify(request.actions))), []];
    case "catalogSaveNeedsNameDialog":
      return [catalog.saveNeedsNameDialog(request.info), []];
    case "catalogUnsavedHeader":
      return [catalog.unsavedHeader(request.name, request.transfer), []];
    case "catalogPrinterModelInfo":
      return [JSON.parse(catalog.printerModelInfo(request.model)), []];
    case "catalogInstalledFilaments":
      return [JSON.parse(catalog.installedFilaments(JSON.stringify(request.installed))), []];
    case "catalogSelectCompatibleFilaments":
      return [
        JSON.parse(
          catalog.selectCompatibleFilaments(
            request.printer,
            request.process,
            JSON.stringify(request.filaments),
            JSON.stringify(request.installed),
          ),
        ),
        [],
      ];
    case "catalogNormalizeFilamentSlots":
      return [JSON.parse(catalog.normalizeFilamentSlots(request.printer, JSON.stringify(request.state))), []];
    case "catalogSyncAmsList":
      return [JSON.parse(catalog.syncAmsList(JSON.stringify(request.request))), []];
    case "catalogSyncHubAmsList":
      return [JSON.parse(catalog.syncHubAmsList(request.printerJson, JSON.stringify(request.project))), []];
    case "catalogSetInstalledPrinters":
      catalog.setInstalledPrinters(JSON.stringify(request.installed));
      return [undefined, []];
    case "catalogSystemPrinter":
      return [JSON.parse(catalog.systemPrinter(request.model, request.variant)), []];
    case "catalogCompatiblePrint":
      return [JSON.parse(catalog.compatiblePrint(request.printer, request.current)), []];
    case "catalogGuideFilaments":
      return [JSON.parse(catalog.guideFilaments()), []];
  }
}
