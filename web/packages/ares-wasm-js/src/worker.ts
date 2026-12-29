/// <reference lib="webworker" />
import init, {
  GCodePlugin,
  PlaterClipboard,
  type PlaterSession,
  type PresetCatalog,
  cadTriangleCount,
  decodeConfigValuesJson,
  encodeConfigValuesJson,
  exportPlateSlicedFile,
  filamentTypeDisplay,
  guideModels,
  loadScene,
  orcaSlicerVersion,
  parsePresetBundle,
  placementScene,
  printConfigDef,
  profileSettings,
  recalculateFlushingVolumes,
  resolveDefaultBedType,
  sliceProjectPlateProcessedWithCatalog,
  sliceProjectPlateProcessedWithCatalogAndPlugin,
  sliceProjectPlateProcessedWithCatalogHandle,
  sliceProjectPlateProcessedWithPlugin,
  sliceWithProfilesProcessed,
  slice_stl,
} from "./wasm/ares_wasm.js";
import { importArchive } from "./archiveImport.js";
import type { PrintConfigDef } from "./configDef.js";

import type { WorkerRequest, WorkerResponse } from "./protocol.js";
import type { SliceResult } from "./toolpaths.js";
import { catalogFor, catalogHandleFor, handleCatalog } from "./workerCatalog.js";
import { crash, trapped } from "./workerCrash.js";
import { errorMessage, failureOf, postResponse } from "./workerErrors.js";

import { loadJsRunner } from "./workerJsRunner.js";

import { handlePlater, isPlaterRequest } from "./workerPlater.js";
import { sceneResult } from "./workerScene.js";

import { handleProjectSession } from "./workerProjectSession.js";
import { handleViewer, owned, processedResult, replaceViewer } from "./workerViewer.js";

declare const self: DedicatedWorkerGlobalScope;
const catalogs = new Map<number, PresetCatalog>();
const sessions = new Map<number, PlaterSession>();
let clipboard: PlaterClipboard | undefined;
const platerClipboard = () => (clipboard ??= new PlaterClipboard());
let jsRunnerUrl: string | undefined;

async function handle(request: WorkerRequest): Promise<[unknown, Transferable[]]> {
  if (isPlaterRequest(request)) return handlePlater(request, { sessions, catalogs, platerClipboard });
  switch (request.kind) {
    case "init":
      await init({ module_or_path: request.wasmUrl });
      jsRunnerUrl = request.jsRunnerUrl;
      return [undefined, []];
    case "printConfigDef": {
      const definition: PrintConfigDef = JSON.parse(new TextDecoder().decode(printConfigDef()));
      return [definition, []];
    }
    case "resolveDefaultBedType":
      return [resolveDefaultBedType(request.hint, request.modelId), []];
    case "filamentTypeDisplay":
      return [filamentTypeDisplay(request.config, request.slot), []];
    case "orcaSlicerVersion":
      return [orcaSlicerVersion(), []];
    case "cadTriangleCount":
      return [cadTriangleCount(request.input, request.linearDeflection, request.angleDeflection), []];
    case "loadScene":
      return sceneResult(loadScene(request.input));
    case "placementScene": {
      const { input, filename, catalog, selection, options } = request;
      return sceneResult(placementScene(input, filename, catalogHandleFor(catalog, catalogs), selection, options));
    }
    case "sliceProject": {
      const { plugin: wasm, jsPlugin: js } = request;
      if (wasm && js) throw new Error("Attach either a WASM or a JavaScript plugin");
      if (wasm || js) {
        const { input, plate, overrides } = request;
        const catalog = request.catalog === undefined ? undefined : catalogHandleFor(request.catalog, catalogs);
        const plugin = js
          ? GCodePlugin.fromJavaScript(await loadJsRunner(jsRunnerUrl), js.source, js.declarationJson)
          : new GCodePlugin(wasm!.wasm, wasm!.declarationJson);
        return processedResult(
          catalog === undefined
            ? sliceProjectPlateProcessedWithPlugin(input, plate, overrides, plugin)
            : sliceProjectPlateProcessedWithCatalogAndPlugin(input, plate, overrides, plugin, catalog),
        );
      }
      // Both palettes come from GCodeProcessorResult.
      const output =
        request.catalog !== undefined
          ? sliceProjectPlateProcessedWithCatalogHandle(
              request.input,
              request.plate,
              request.overrides,
              catalogHandleFor(request.catalog, catalogs),
            )
          : await sliceProjectPlateProcessedWithCatalog(request.input, request.plate, request.overrides, undefined);
      return processedResult(output);
    }
    case "projectSessionOpen":
    case "projectSessionReplace":
    case "projectSessionSlice":
    case "projectSessionClose":
      return handleProjectSession(request);
    case "sliceWithProfiles": {
      const { input, filename, catalog, selection, options } = request;
      return processedResult(
        sliceWithProfilesProcessed(input, filename, catalogHandleFor(catalog, catalogs), selection, options),
      );
    }
    case "profileSettings": {
      const { input, filename, catalog, selection, options } = request;
      return [
        JSON.parse(profileSettings(input, filename, catalogHandleFor(catalog, catalogs), selection, options)),
        [],
      ];
    }
    case "recalculateFlushingVolumes": {
      const { catalogId, selection, options, slot } = request;
      return [JSON.parse(recalculateFlushingVolumes(catalogFor(catalogId, catalogs), selection, options, slot)), []];
    }
    case "sliceStl": {
      replaceViewer();
      const result: SliceResult = {
        gcode: owned(await slice_stl(request.input, request.options)),
        toolpaths: null,
        gcodeCheckResult: {
          errorCode: 0,
          printAreaErrorInfos: {},
          printHeightErrorInfos: {},
          toolpathOutside: false,
          toolHeightOutside: false,
          filamentPrintableConflict: [],
        },
        warnings: [],
      };
      return [result, [result.gcode.buffer]];
    }
    case "exportPlateSlicedFile": {
      const archive = owned(await exportPlateSlicedFile(request.input, request.filename, request.gcode));
      return [archive, [archive.buffer]];
    }
    case "parsePresetBundle":
      return [JSON.parse(parsePresetBundle(request.input, request.filename)), []];
    case "filterCompatiblePresets":
      return [
        JSON.parse(catalogHandleFor(request.catalog, catalogs).filterCompatible(request.printer, request.process)),
        [],
      ];
    case "loadPresetBundle":
      catalogHandleFor(request.catalog, catalogs).loadPresetBundle();
      return [undefined, []];
    case "guideModels":
      return [JSON.parse(guideModels(request.input)), []];
    case "catalogCreate":
    case "catalogAddVendor":
    case "catalogAddImport":
    case "catalogFilter":
    case "catalogPrinters":
    case "catalogPrinterModels":
    case "catalogSimilarPrinter":
    case "catalogPresetValues":
    case "catalogProcessConfig":
    case "catalogProcessNameTaken":
    case "catalogProcessDirtyOptions":
    case "catalogProcessSaveAs":
    case "catalogPrinterModelInfo":
    case "catalogInstalledFilaments":
    case "catalogSelectCompatibleFilaments":
    case "catalogNormalizeFilamentSlots":
    case "catalogSyncAmsList":
    case "catalogSyncHubAmsList":
    case "catalogSetInstalledPrinters":
    case "catalogSystemPrinter":
    case "catalogCompatiblePrint":
    case "catalogGuideFilaments":
    case "catalogFree":
      return handleCatalog(request, catalogs);
    case "importThreeMf":
      return [importArchive(request, sessions, catalogs), []];
    case "decodeConfigValues":
      try {
        return [JSON.parse(decodeConfigValuesJson(JSON.stringify(request.entries))), []];
      } catch (error) {
        throw new Error(errorMessage(error), { cause: error });
      }
    case "encodeConfigValues": {
      for (const [key, value] of request.entries) {
        if (value === undefined) throw new Error(`${key} = undefined: expected a config value`);
      }
      try {
        return [JSON.parse(encodeConfigValuesJson(JSON.stringify(request.entries))), []];
      } catch (error) {
        throw new Error(errorMessage(error), { cause: error });
      }
    }
    case "viewRange":
    case "viewColors":
    case "prepareViewerTextures":
    case "movesSlider":
    case "movesHigher":
      return handleViewer(request);
  }
}

let messageQueue = Promise.resolve();

async function processMessage(request: WorkerRequest): Promise<void> {
  if (crash !== undefined) {
    postResponse(self, request.id, { id: request.id, ok: false, error: crash }, []);
    return;
  }
  let response: WorkerResponse;
  let transfer: Transferable[] = [];
  try {
    const [value, buffers] = await handle(request);
    response = { id: request.id, ok: true, value };
    transfer = buffers;
  } catch (error) {
    if (trapped(error)) return;
    const failure = failureOf(error);
    response = {
      id: request.id,
      ok: false,
      error: errorMessage(error),
      ...(failure === undefined ? {} : { failure }),
    };
  }
  postResponse(self, request.id, response, transfer);
}

self.onmessage = ({ data: request }: MessageEvent<WorkerRequest>) => {
  // After a trap the earlier promise never settles; answer the new request directly.
  messageQueue = crash === undefined ? messageQueue.then(() => processMessage(request)) : processMessage(request);
};
