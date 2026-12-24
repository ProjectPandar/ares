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
  guideModels,
  loadScene,
  orcaSlicerVersion,
  parsePresetBundle,
  placementScene,
  printConfigDef,
  processExtruderSwitch,
  profileSettings,
  recalculateFlushingVolumes,
  resolveDefaultBedType,
  sliceProjectPlateProcessedWithCatalog,
  sliceProjectPlateProcessedWithCatalogAndPlugin,
  sliceProjectPlateProcessedWithCatalogHandle,
  sliceProjectPlateProcessedWithPlugin,
  sliceWithProfilesProcessed,
  type SceneData,
  slice_stl,
} from "./wasm/ares_wasm.js";
import { currentProfiles, importArchive } from "./archiveImport.js";
import type { PrintConfigDef } from "./configDef.js";
import { applyEdit, freeSnapshots, handlePlaterSnapshots } from "./platerEdit.js";
import type { WorkerRequest, WorkerResponse } from "./protocol.js";
import type { SliceResult } from "./toolpaths.js";
import type { Scene } from "./types.js";
import { catalogHandleFor, handleCatalog } from "./workerCatalog.js";
import { crash, trapped } from "./workerCrash.js";
import { loadJsRunner } from "./workerJsRunner.js";
import { paintedFacets } from "./workerPaint.js";
import { handlePlaterSource } from "./workerPlaterSource.js";
import { handleProjectOption } from "./workerProjectOptions.js";
import { handleProjectSession } from "./workerProjectSession.js";
import {
  activatePlateViewer,
  dropPlateViewer,
  dropPlateViewers,
  handleViewer,
  keepPlateViewer,
  owned,
  processedResult,
  replaceViewer,
} from "./workerViewer.js";

declare const self: DedicatedWorkerGlobalScope;
const catalogs = new Map<number, PresetCatalog>();
const sessions = new Map<number, PlaterSession>();
let clipboard: PlaterClipboard | undefined;
const platerClipboard = () => (clipboard ??= new PlaterClipboard());
let jsRunnerUrl: string | undefined;
/** G-code and libvgcode toolpaths of a processed slice; its vertices stay loaded for `viewRange`. */
function sceneResult(data: SceneData): [Scene, Transferable[]] {
  const positions = data.takePositions();
  const indices = data.takeIndices();
  const scene: Scene = { ...JSON.parse(data.metadata), positions, indices };
  data.free();
  return [scene, [positions.buffer, indices.buffer]];
}

/** Posts each slicing status of request `id` to the client before the request's response. */
function reportStatus(id: number) {
  return (percent: number, text: string) =>
    self.postMessage({ id, status: { percent, text } } satisfies WorkerResponse);
}

async function handle(request: WorkerRequest): Promise<[unknown, Transferable[]]> {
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
      return [JSON.parse(recalculateFlushingVolumes(catalogs.get(catalogId)!, selection, options, slot)), []];
    }
    case "sliceStl": {
      replaceViewer();
      const result: SliceResult = {
        gcode: owned(await slice_stl(request.input, request.options)),
        toolpaths: null,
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
    case "platerCurrentProfiles":
      return [currentProfiles(request, sessions), []];
    case "platerCreate":
    case "platerCreateWithProfiles":
    case "platerCreateFromStlFiles":
    case "platerCreateFromStlFilesWithProfiles":
    case "platerCreateFromStep":
    case "platerCreateFromStepWithProfiles":
    case "platerProfileSettings":
      return [handlePlaterSource(request, sessions, catalogs), []];
    case "platerScene":
      return sceneResult(sessions.get(request.sessionId)!.scene());
    case "platerLayOnFacePlanes":
      return [JSON.parse(sessions.get(request.sessionId)!.layOnFacePlanes(request.object, request.instance)), []];
    case "platerInvalidValues":
      return [JSON.parse(sessions.get(request.sessionId)!.invalidValues()), []];
    case "platerPlateTicks":
      return [JSON.parse(sessions.get(request.sessionId)!.plateTicks(request.plate)), []];
    case "platerEdit": {
      const session = sessions.get(request.sessionId)!;
      applyEdit(session, request.edit, platerClipboard());
      // A tick change invalidates its own plate's slice alone (Plater.cpp:8205-8210).
      if (request.edit.op === "setPlateTicks") dropPlateViewer(request.sessionId, request.edit.plate + 1, true);
      else if (request.edit.op !== "copySelection" && request.edit.op !== "copyParts")
        dropPlateViewers(request.sessionId);
      return [JSON.parse(session.layout()), []];
    }
    case "platerLayout":
      return [JSON.parse(sessions.get(request.sessionId)!.layout()), []];
    case "platerTakeSnapshot":
    case "platerLoadSnapshot":
    case "platerDropSnapshots":
      return handlePlaterSnapshots(request, sessions);
    case "platerArrangeSettings": {
      const session = sessions.get(request.sessionId)!;
      const settings = {
        defaults: JSON.parse(session.defaultArrangeSettings()),
        key: session.arrangeSettingsKey(),
        showsCalibrationRegion: session.showsCalibrationRegion(),
      };
      return [settings, []];
    }
    case "platerShownArrangeSettings":
      return [JSON.parse(sessions.get(request.sessionId)!.shownArrangeSettings(JSON.stringify(request.settings))), []];
    case "platerSetInstalledVendors":
      sessions.get(request.sessionId)!.setInstalledVendors(catalogs.get(request.catalogId)!);
      return [undefined, []];
    case "platerBoundingSphere":
      return [[...sessions.get(request.sessionId)!.boundingSphere(request.object, request.instance)], []];
    case "platerAbsoluteRotation":
      return [[...sessions.get(request.sessionId)!.absoluteRotation(request.object, request.instance)], []];
    case "platerInstanceFrame":
      return [
        JSON.parse(
          sessions.get(request.sessionId)!.instanceFrame(request.object, request.instance, request.coordinates),
        ),
        [],
      ];
    case "platerScaleAndSize": {
      const values = sessions
        .get(request.sessionId)!
        .scaleAndSize(request.object, request.instance, request.coordinates);
      return [{ scale: [...values.subarray(0, 3)], size: [...values.subarray(3)] }, []];
    }
    case "platerSlice": {
      const result = processedResult(
        await sessions
          .get(request.sessionId)!
          .sliceProcessed(request.plate, request.overrides, reportStatus(request.id)),
      );
      keepPlateViewer(request.sessionId, request.plate);
      return result;
    }
    case "platerSliceWithProfiles": {
      const { sessionId, plate, catalog, selection, options } = request;
      const result = processedResult(
        await sessions
          .get(sessionId)!
          .sliceWithProfilesProcessed(
            catalogHandleFor(catalog, catalogs),
            selection,
            options,
            reportStatus(request.id),
          ),
      );
      keepPlateViewer(sessionId, plate);
      return result;
    }
    case "platerLayerHeightProfile": {
      const { sessionId, object, edit, settings } = request;
      const session = sessions.get(sessionId)!;
      const json = JSON.stringify(edit);
      const profile =
        "overrides" in settings
          ? session.editLayerHeightProfile(object, json, settings.overrides)
          : session.editLayerHeightProfileWithProfiles(
              object,
              json,
              catalogHandleFor(settings.catalog, catalogs),
              JSON.stringify([settings.selection, settings.options]),
            );
      if (edit.op === "adaptive" || edit.op === "smooth" || edit.op === "reset" || edit.op === "brushAccept")
        dropPlateViewers(sessionId);
      return [profile, [profile.buffer]];
    }
    case "platerLayerHeightTexture": {
      const texture = sessions.get(request.sessionId)!.layerHeightBrushTexture(request.object);
      return [texture, [texture.buffer]];
    }
    case "platerPaintedFacets":
      return paintedFacets(sessions.get(request.sessionId)!, request.object, request.volume);
    case "platerSaveProject": {
      const project = sessions.get(request.sessionId)!.saveProject(request.overrides);
      return [project, [project.buffer]];
    }
    case "processExtruderSwitch":
      return [JSON.parse(processExtruderSwitch(request.config)), []];
    case "platerPurgeMode":
    case "printerPurgeMode":
    case "platerNozzleCount":
    case "printerNozzleCount":
    case "chooseNozzleCount":
    case "platerFlushingVolumes":
      return [handleProjectOption(request, sessions, catalogs), []];
    case "platerSaveProjectWithProfiles": {
      const { sessionId, catalog, selection, options } = request;
      const project = sessions
        .get(sessionId)!
        .saveProjectWithProfiles(catalogHandleFor(catalog, catalogs), selection, options);
      return [project, [project.buffer]];
    }
    case "platerPreview":
      return [activatePlateViewer(request.sessionId, request.plate), []];
    case "platerPlateFilamentGrouping":
      return [JSON.parse(sessions.get(request.sessionId)!.plateFilamentGrouping(request.index)), []];
    case "platerShowsFlushOptions":
      return [sessions.get(request.sessionId)!.showsFlushOptions(request.object), []];
    case "platerWouldSplitLeaveFloatingParts":
      return [sessions.get(request.sessionId)!.wouldSplitLeaveFloatingParts(request.object), []];
    case "platerCanDropObjects":
      return [sessions.get(request.sessionId)!.canDropObjects(Uint32Array.from(request.selection.flat())), []];
    case "platerCanDropParts":
      return [sessions.get(request.sessionId)!.canDropParts(Uint32Array.from(request.parts.flat())), []];
    case "platerSetPlateFilamentGrouping": {
      const { sessionId, index, mode, maps } = request;
      const changed = sessions.get(sessionId)!.setPlateFilamentGrouping(index, mode, maps && Int32Array.from(maps));
      if (changed) dropPlateViewer(sessionId, index + 1);
      return [changed, []];
    }
    case "platerPlateFilamentSequences":
      return [JSON.parse(sessions.get(request.sessionId)!.plateFilamentSequences(request.index)), []];
    case "platerSetPlateFilamentSequences": {
      const { sessionId, index, sequences } = request;
      const changed = sessions.get(sessionId)!.setPlateFilamentSequences(index, sequences);
      if (changed) dropPlateViewer(sessionId, index + 1);
      return [changed, []];
    }
    case "platerFree":
      dropPlateViewers(request.sessionId);
      freeSnapshots(request.sessionId);
      sessions.get(request.sessionId)!.free();
      sessions.delete(request.sessionId);
      return [undefined, []];
    case "decodeConfigValues":
      try {
        return [JSON.parse(decodeConfigValuesJson(JSON.stringify(request.entries))), []];
      } catch (error) {
        throw new Error(String(error), { cause: error });
      }
    case "encodeConfigValues": {
      for (const [key, value] of request.entries) {
        if (value === undefined) throw new Error(`${key} = undefined: expected a config value`);
      }
      try {
        return [JSON.parse(encodeConfigValuesJson(JSON.stringify(request.entries))), []];
      } catch (error) {
        throw new Error(String(error), { cause: error });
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

self.onmessage = async ({ data: request }: MessageEvent<WorkerRequest>) => {
  if (crash !== undefined) {
    self.postMessage({ id: request.id, ok: false, error: crash } satisfies WorkerResponse);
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
    response = { id: request.id, ok: false, error: String(error) };
  }
  self.postMessage(response, transfer);
};
