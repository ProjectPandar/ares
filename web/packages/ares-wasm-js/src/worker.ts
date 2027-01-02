/// <reference lib="webworker" />
import init, {
  GCodePlugin,
  PlaterClipboard,
  type ModelFileHandle,
  type PlaterSession,
  type PresetCatalog,
  type PreparedGeometry,
  type ZipArchiveHandle,
  allPlatesStats,
  BedShapeSession,
  customGcodeFullConfigDefaultKeys,
  customGcodeOptionPlaceholders,
  customGcodePlaceholders,
  customGcodePresetOptionKeys,
  customGcodeWarning,
  exportPlateSlicedFile,
  filamentTypeDisplay,
  guideModels,
  insertCustomGcodePlaceholder,
  optionScopes,
  orcaSlicerVersion,
  parseLayerRangeBound,
  parsePresetBundle,
  parsePresetImport,
  openZipArchive,
  placementScene,
  printConfigDef,
  processExtruderSwitch,
  readModelFileGeometry,
  readThreeMfGeometry,
  profileSettings,
  recalculateFlushingVolumes,
  resolveDefaultBedType,
  searchSettings,
  sliceProjectPlateProcessedWithCatalog,
  sliceProjectPlateProcessedWithCatalogAndPlugin,
  sliceProjectPlateProcessedWithCatalogHandle,
  sliceProjectPlateProcessedWithPlugin,
  sliceWithProfilesProcessed,
  slice_stl,
  validateWithProfilesProcessed,
  imexModeTable,
  imexModeTableAction,
} from "./wasm/ares_wasm.js";
import { currentProfiles, importArchive } from "./archiveImport.js";
import type { PrintConfigDef } from "./configDef.js";
import {
  handlePlaterEdit,
  handlePlaterMisc,
  handleSvgVolumeFile,
  handleSvgVolumeSettings,
  handleTextFontMetadata,
  handleTextMissingGlyphs,
  handleTextVolumeSettings,
  sessionFor,
} from "./platerEdit.js";
import { handlePlaterFixModel } from "./platerFixModel.js";
import { handlePlaterMeshBoolean } from "./platerMeshBoolean.js";
import { handleBrimEars } from "./workerBrimEars.js";
import { handleCenterOfMass } from "./workerCenterOfMass.js";
import { handleModelFile, handleNamedModelFile } from "./modelFileWorker.js";
import { handleTextureImport } from "./textureImportWorker.js";
import type { TextureImportHandle } from "./wasm/ares_wasm.js";
import { handleLayerRangePlan } from "./layerRangesWorker.js";
import { handleObjectTable } from "./objectTableWorker.js";
import { handleConfigValues } from "./workerConfigValues.js";
import { handlePlaterQueries } from "./workerPlaterQueries.js";
import { handleStepRequest, readStepGeometryModelFile, setStepWasmUrl } from "./workerStep.js";
import { sceneResult } from "./workerScene.js";
import type { ObjectTableWorkerRequest } from "./objectTableProtocol.js";
import type { WorkerRequest } from "./protocol.js";
import { startWorker } from "./workerQueue.js";
import { catalogFor, catalogHandleFor, handleCatalog } from "./workerCatalog.js";
import { reportStatus } from "./workerErrors.js";
import { bytesResult, exportDrcResult, exportStlResult, picturePayload } from "./workerExport.js";
import { loadJsRunner } from "./workerJsRunner.js";
import { paintStep, paintedFacets } from "./workerPaint.js";
import { handlePlaterSource } from "./workerPlaterSource.js";
import { handlePlaterSimplify } from "./workerSimplify.js";
import { handleSpiralVase } from "./workerSpiralVase.js";
import { handleProjectOption } from "./workerProjectOptions.js";
import { handleCutPlane } from "./workerCutPlane.js";
import { acceptSliceHandOverResult, sliceHandOverResult } from "./workerHandOver.js";
import { handleProjectSession } from "./workerProjectSession.js";
import { plateTicksResult } from "./workerTicks.js";
import { imexModesResult } from "./workerImex.js";
import { handleConfigRuleRequest } from "./workerConfigRules.js";
import { handleMeasure } from "./workerMeasure.js";
import {
  activatePlateViewer,
  dropPlateViewer,
  dropPlateViewers,
  handleViewer,
  keepPlateViewer,
  owned,
  processedResult,
  replaceViewer,
  stlResult,
} from "./workerViewer.js";
const catalogs = new Map<number, PresetCatalog>();
const sessions = new Map<number, PlaterSession>();
const modelFiles = new Map<number, ModelFileHandle>();
const sectionTokens = new Map<number, number>();
const preparedGeometry = new Map<string, PreparedGeometry>();
const textureImports = new Map<number, TextureImportHandle>();
const zipArchives = new Map<number, ZipArchiveHandle>();
const session = (id: number) => sessionFor(id, sessions);

const bedShapeSessions = new Map<number, BedShapeSession>();
let nextBedShapeSession = 0;
let clipboard: PlaterClipboard | undefined;
const platerClipboard = () => (clipboard ??= new PlaterClipboard());
let jsRunnerUrl: string | undefined;
type AnyWorkerRequest = WorkerRequest | ObjectTableWorkerRequest;
async function handle(request: AnyWorkerRequest): Promise<[unknown, Transferable[]]> {
  const measured = handleMeasure(request as WorkerRequest, sessions);
  if (measured) return measured;
  const centerOfMass = handleCenterOfMass(request as WorkerRequest, sessions);
  if (centerOfMass) return centerOfMass;
  switch (request.kind) {
    case "init":
      await init({ module_or_path: request.wasmUrl });
      jsRunnerUrl = request.jsRunnerUrl;
      setStepWasmUrl(request.stepWasmUrl);
      return [undefined, []];
    case "printConfigDef": {
      const definition: PrintConfigDef = JSON.parse(new TextDecoder().decode(printConfigDef()));
      return [definition, []];
    }
    case "settingsSearch":
      return [JSON.parse(searchSettings(request.catalogJson, request.query, request.mode, request.optionKind)), []];
    case "optionScopes":
      return [JSON.parse(optionScopes()), []];
    case "resolveDefaultBedType":
      return [resolveDefaultBedType(request.hint, request.modelId), []];
    case "filamentTypeDisplay":
      return [filamentTypeDisplay(request.config, request.slot), []];
    case "customGcodePlaceholders":
      return [JSON.parse(customGcodePlaceholders(request.key)), []];
    case "customGcodeOptionPlaceholders":
      return [JSON.parse(customGcodeOptionPlaceholders(request.keys)), []];
    case "customGcodePresetOptionKeys":
      return [JSON.parse(customGcodePresetOptionKeys(request.presetKind)), []];
    case "customGcodeFullConfigDefaultKeys":
      return [JSON.parse(customGcodeFullConfigDefaultKeys()), []];
    case "insertCustomGcodePlaceholder":
      return [JSON.parse(insertCustomGcodePlaceholder(request.text, request.cursor, request.value)), []];
    case "customGcodeWarning": {
      const warning = customGcodeWarning(request.title, request.gcode, request.isBbl);
      return [typeof warning === "string" ? JSON.parse(warning) : null, []];
    }
    case "orcaSlicerVersion":
      return [orcaSlicerVersion(), []];
    case "allPlatesStats":
      return [JSON.parse(allPlatesStats(JSON.stringify(request.plates), request.useInches ?? false)), []];
    case "parseLayerRangeBound":
      return [parseLayerRangeBound(request.text), []];
    case "platerLayerRangePlan":
      return [handleLayerRangePlan(request, sessions), []];
    case "bedShapeCreate": {
      const bedShape = new BedShapeSession(request.points, request.texture, request.model);
      const sessionId = nextBedShapeSession++;
      bedShapeSessions.set(sessionId, bedShape);
      return [{ ...JSON.parse(bedShape.state()), sessionId }, []];
    }
    case "bedShapeRequest": {
      const bedShape = bedShapeSessions.get(request.sessionId);
      if (!bedShape) throw new Error("Bed Shape session is not open");
      const response = JSON.parse(bedShape.request(request.op, request.a, request.b));
      response.state.sessionId = request.sessionId;
      return [response, []];
    }
    case "bedShapeLoadStl": {
      const bedShape = bedShapeSessions.get(request.sessionId);
      if (!bedShape) throw new Error("Bed Shape session is not open");
      const response = JSON.parse(bedShape.load_stl(request.filename, request.input));
      response.state.sessionId = request.sessionId;
      return [response, []];
    }
    case "bedShapeClose": {
      const bedShape = bedShapeSessions.get(request.sessionId);
      if (bedShape) {
        bedShapeSessions.delete(request.sessionId);
        bedShape.free();
      }
      return [undefined, []];
    }
    case "platerCutSection": {
      const latest = sectionTokens.get(request.sessionId) ?? 0;
      if (request.token < latest) return [null, []];
      sectionTokens.set(request.sessionId, request.token);
      const section = session(request.sessionId).cutSection(request.fill, request.fromBelow);
      return [section, [section.buffer]];
    }
    case "platerCutGroovePreview": {
      const latest = sectionTokens.get(request.sessionId) ?? 0;
      if (request.token < latest) return [null, []];
      sectionTokens.set(request.sessionId, request.token);
      const halves = session(request.sessionId).cutGroovePreview(
        JSON.stringify(request.frame),
        JSON.stringify(request.groove),
      );
      return [halves, [halves.buffer]];
    }
    case "platerSectionCaps": {
      const latest = sectionTokens.get(request.sessionId) ?? 0;
      if (request.token < latest) return [null, []];
      sectionTokens.set(request.sessionId, request.token);
      const caps = session(request.sessionId).sectionCaps(
        Float64Array.from(request.normal),
        request.ratio,
        request.toolpathBox ? Float64Array.from(request.toolpathBox) : undefined,
      );
      return [caps, [caps.buffer]];
    }
    case "cadTriangleCount":
    case "loadScene":
    case "platerCreateFromStep":
    case "platerCreateFromStepWithProfiles":
      return handleStepRequest(request, sessions, catalogs);
    case "modelFileRead":
    case "modelFileFinish":
    case "modelFileFinishWithProfiles":
    case "modelFileDiscard":
      return handleNamedModelFile(request, sessions, modelFiles, catalogs, sectionTokens);
    case "geometryFileRead": {
      const modelHandle =
        request.geometry === "model"
          ? readModelFileGeometry(request.input, request.filename)
          : request.geometry === "step"
            ? await readStepGeometryModelFile(request)
            : readThreeMfGeometry(
                request.input,
                catalogHandleFor(request.catalog!, catalogs),
                JSON.stringify({
                  filename: request.filename,
                  selectionJson: request.selection,
                  optionsJson: request.options,
                  currentCatalog: request.currentCatalog,
                }),
              );
      try {
        const info = JSON.parse(modelHandle.info());
        modelFiles.set(request.handleId, modelHandle);
        return [info, []];
      } catch (error) {
        modelHandle.free();
        throw error;
      }
    }
    case "textureImportLoad":
    case "textureImportCompute":
    case "textureImportMatch":
    case "textureImportRetarget":
    case "textureImportPreview":
    case "textureImportClose":
      return handleTextureImport(request, textureImports);
    case "platerApplyTexturedImport": {
      const textureHandle = textureImports.get(request.textureHandle);
      if (!textureHandle) throw new Error(`texture import handle ${request.textureHandle} is not open`);
      const result = JSON.parse(session(request.sessionId).applyTexturedMeshImport(request.object, textureHandle));
      dropPlateViewers(request.sessionId);
      return [result, []];
    }
    case "zipArchiveOpen": {
      const archiveHandle = openZipArchive(request.input);
      try {
        const entries = JSON.parse(archiveHandle.entries());
        zipArchives.set(request.archiveId, archiveHandle);
        return [entries, []];
      } catch (error) {
        archiveHandle.free();
        throw error;
      }
    }
    case "zipArchiveRead": {
      const archiveHandle = zipArchives.get(request.archiveId);
      if (!archiveHandle) throw new Error("ZIP archive handle is closed");
      return [archiveHandle.read(request.index), []];
    }
    case "zipArchiveClose":
      zipArchives.get(request.archiveId)?.free();
      zipArchives.delete(request.archiveId);
      return [undefined, []];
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
              request.cancel,
            )
          : await sliceProjectPlateProcessedWithCatalog(
              request.input,
              request.plate,
              request.overrides,
              undefined,
              request.cancel,
            );
      return processedResult(output);
    }
    case "projectSessionOpen":
    case "projectSessionReplace":
    case "projectSessionSlice":
    case "projectSessionClose":
      return handleProjectSession(request);
    case "sliceWithProfiles": {
      const { input, filename, catalog, selection, options, cancel } = request;
      return processedResult(
        sliceWithProfilesProcessed(input, filename, catalogHandleFor(catalog, catalogs), selection, options, cancel),
      );
    }
    case "validateWithProfiles": {
      const { input, filename, catalog, selection, options } = request;
      return [
        JSON.parse(
          validateWithProfilesProcessed(input, filename, catalogHandleFor(catalog, catalogs), selection, options),
        ),
        [],
      ];
    }
    case "profileSettings": {
      const { input, filename, catalog, selection, options } = request;
      return [
        JSON.parse(profileSettings(input, filename, catalogHandleFor(catalog, catalogs), selection, options)),
        [],
      ];
    }
    case "recalculateFlushingVolumes": {
      const { catalogId, selection, options, slots } = request;
      return [
        JSON.parse(
          recalculateFlushingVolumes(
            catalogFor(catalogId, catalogs),
            selection,
            options,
            slots === undefined ? undefined : Int32Array.from(slots),
          ),
        ),
        [],
      ];
    }
    case "sliceStl":
      replaceViewer();
      return stlResult(owned(await slice_stl(request.input, request.options)));
    case "exportPlateSlicedFile": {
      const archive = owned(await exportPlateSlicedFile(request.input, request.filename, request.gcode));
      return [archive, [archive.buffer]];
    }
    case "parsePresetBundle":
      return [JSON.parse(parsePresetBundle(request.input, request.filename)), []];
    case "parsePresetImport":
      return [JSON.parse(parsePresetImport(request.inputs, JSON.stringify(request.names))), []];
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
    case "catalogJson":
    case "catalogAddVendor":
    case "catalogAddImport":
    case "catalogFilter":
    case "catalogPrinters":
    case "catalogPrinterModels":
    case "catalogSimilarPrinter":
    case "catalogPrinterPresetVariant":
    case "catalogPrinterPresetOfVariant":
    case "catalogPresetValues":
    case "catalogFilamentCreateChoices":
    case "catalogFilamentCreatePlan":
    case "catalogFilamentCreateId":
    case "catalogCloneFilamentPresets":
    case "catalogCustomFilaments":
    case "catalogPrinterCreateOptions":
    case "catalogPrinterCreateChoices":
    case "catalogPrinterCreatePlan":
    case "catalogCreatePrinterPresets":
    case "catalogPrinterPage2Choices":
    case "catalogPrinterPage2Presets":
    case "catalogPrinterCreateNameExists":
    case "catalogPrinterCreateMessage":
    case "catalogProcessConfig":
    case "catalogProcessNameTaken":
    case "catalogProcessDirtyOptions":
    case "catalogProcessSaveAs":
    case "catalogPresetConfig":
    case "catalogPresetNameTaken":
    case "catalogPresetDirtyOptions":
    case "catalogPresetSaveAs":
    case "catalogPresetChangeRows":
    case "catalogPresetTransfer":
    case "catalogPresetSavedConfig":
    case "catalogPresetKeepConfig":
    case "catalogProjectPresetPrompt":
    case "catalogRememberedPresetAction":
    case "catalogSaveNeedsNameDialog":
    case "catalogUnsavedHeader":
    case "catalogPresetCheckName":
    case "catalogPresetInfo":
    case "catalogPresetCanDelete":
    case "catalogDeletePreset":
    case "catalogPresetDeletePrompt":
    case "catalogPresetDeleteReplacement":
    case "catalogPresetUserPresetsForPrinter":
    case "catalogPresetTemperatureWarning":
    case "catalogBedAssets":
    case "catalogPresetExportChoices":
    case "catalogExportPresetBundle":
    case "catalogReplaceImport":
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
    case "platerCreateFromModelFileWithProfiles":
    case "platerCreateEmptyWithProfiles":
    case "platerCreateFromModelFiles":
    case "platerCreateFromModelFilesWithProfiles":
    case "platerCreateTemperatureCalibration":
    case "platerCreatePressureAdvanceCalibration":
    case "platerCreateFlowRateCalibration":
    case "platerCreateFromStlFiles":
    case "platerCreateFromStlFilesWithProfiles":
    case "platerProfileSettings":
      return [handlePlaterSource(request, sessions, catalogs), []];
    case "platerCutPlane":
      return handleCutPlane(request, sessions);
    case "platerTakeSnapshot":
    case "platerLoadSnapshot":
    case "platerDropSnapshots":
    case "platerScene":
    case "platerTakeCalibrationEdits":
    case "platerTakeCalibrationNotices":
    case "platerLayOnFacePlanes":
    case "platerListDropTargets":
    case "platerInvalidValues":
    case "platerArrangeSettings":
      return handlePlaterQueries(request, sessions);
    case "platerSelectionGeometry":
      return [
        JSON.parse(session(request.sessionId).selectionGeometry(Uint32Array.from(request.keys), request.coordinates)),
        [],
      ];
    case "platerSinkingContours": {
      const contours = session(request.sessionId).sinkingContours() as {
        object: number;
        volume: number;
        instance: number;
        vertices: Float32Array;
      }[];
      return [contours, contours.map((entry) => entry.vertices.buffer)];
    }
    case "platerApplyConfigChange": {
      const plater = session(request.sessionId);
      const bedChanged = await plater.applyConfigChange(
        catalogHandleFor(request.catalog, catalogs),
        request.selection,
        request.options,
      );
      return [{ bedChanged, layout: JSON.parse(plater.layout()) }, []];
    }
    case "platerPlateTicks":
      return plateTicksResult(request, sessions, catalogs);
    case "platerPlateImexModes":
      return imexModesResult(request, sessions, catalogs);
    case "platerBrimEars":
      return handleBrimEars(request, sessions);
    case "platerUsesPlateName":
      return [session(request.sessionId).usesPlateName(), []];
    case "platerCanSetInstanceToObject":
      return [session(request.sessionId).canSetInstanceToObject(request.object), []];
    case "platerCopyProcessSettings":
      return [
        JSON.parse(session(request.sessionId).copyProcessSettings(request.object, request.volume ?? undefined)),
        [],
      ];
    case "platerPasteProcessSettings": {
      const plater = session(request.sessionId);
      const changed = plater.pasteProcessSettings(
        JSON.stringify({
          targets: request.targets,
          clipboard: request.clipboard,
          selection: request.selection,
          options: request.options,
        }),
        catalogHandleFor(request.catalog, catalogs),
      );
      return [{ changed, layout: JSON.parse(plater.layout()) }, []];
    }
    case "platerEdit":
      return handlePlaterEdit(request, sessions, platerClipboard);
    case "platerTextVolumeSettings":
      return handleTextVolumeSettings(request, sessions);
    case "platerTextFontMetadata":
      return handleTextFontMetadata(request, sessions);
    case "platerTextMissingGlyphs":
      return handleTextMissingGlyphs(request, sessions);
    case "platerSvgVolumeSettings":
      return handleSvgVolumeSettings(request, sessions);
    case "platerSvgVolumeFile":
      return handleSvgVolumeFile(request, sessions);
    case "platerApplySimplifiedMesh":
      return handlePlaterSimplify(request, session(request.sessionId));
    case "platerFixModel":
      return [handlePlaterFixModel(request, session(request.sessionId)), []];
    case "platerMeshBoolean":
      return [handlePlaterMeshBoolean(request, session(request.sessionId)), []];
    case "platerObjectInfo":
      return [
        JSON.parse(session(request.sessionId).selectionInfo(JSON.stringify(request.selection), request.useInches)),
        [],
      ];
    case "platerAddModelFile":
    case "platerLoadPartFile":
    case "platerReplaceVolumeWithModelFile":
    case "platerPrepareGeometryFiles":
    case "platerAddGeometryFiles":
    case "platerDiscardGeometryFiles":
      return handleModelFile(request, sessions, modelFiles, preparedGeometry);
    case "platerPrimitiveSizeFields":
    case "platerSetPartType":
      return handlePlaterMisc(request, sessions);
    case "platerObjectTable":
    case "platerObjectTableSidePanel":
    case "platerObjectTableEdit":
    case "platerObjectTablePastePlan":
      return handleObjectTable(request, sessions);
    case "platerShownArrangeSettings":
      return handlePlaterMisc(request, sessions);
    case "platerSetInstalledVendors":
      session(request.sessionId).setInstalledVendors(catalogFor(request.catalogId, catalogs));
      return [undefined, []];
    case "platerBoundingSphere":
      return [[...session(request.sessionId).boundingSphere(request.object, request.instance)], []];
    case "platerAbsoluteRotation":
      return [[...session(request.sessionId).absoluteRotation(request.object, request.instance)], []];
    case "platerInstanceFrame":
      return [
        JSON.parse(session(request.sessionId).instanceFrame(request.object, request.instance, request.coordinates)),
        [],
      ];
    case "platerScaleAndSize": {
      const values = session(request.sessionId).scaleAndSize(request.object, request.instance, request.coordinates);
      return [{ scale: [...values.subarray(0, 3)], size: [...values.subarray(3)] }, []];
    }
    case "platerSlice": {
      const result = processedResult(
        await session(request.sessionId).sliceProcessed(
          request.plate,
          request.overrides,
          request.allowMixTemp ?? false,
          reportStatus(request.id),
          request.cancel,
        ),
      );
      keepPlateViewer(request.sessionId, request.plate);
      return result;
    }
    case "platerValidate":
      return [
        JSON.parse(
          await session(request.sessionId).validateProcessed(
            request.plate,
            request.overrides,
            request.allowMixTemp ?? false,
          ),
        ),
        [],
      ];
    case "platerValidateWithProfiles": {
      const { sessionId, catalog, selection, options, allowMixTemp } = request;
      return [
        JSON.parse(
          await session(sessionId).validateWithProfilesProcessed(
            catalogHandleFor(catalog, catalogs),
            selection,
            options,
            allowMixTemp ?? false,
          ),
        ),
        [],
      ];
    }
    case "platerSliceWithProfiles": {
      const { sessionId, plate, catalog, selection, options, cancel } = request;
      const result = processedResult(
        await session(sessionId).sliceWithProfilesProcessed(
          catalogHandleFor(catalog, catalogs),
          selection,
          options,
          reportStatus(request.id),
          cancel,
        ),
      );
      keepPlateViewer(sessionId, plate);
      return result;
    }
    case "platerSourceFilename":
      return [session(request.sessionId).sourceFilename(), []];
    case "platerSelectionCatalogJson":
      return [
        session(request.sessionId).selectionCatalogJson(catalogHandleFor(request.catalog, catalogs), request.selection),
        [],
      ];
    case "platerEnableSliceHandOver":
      session(request.sessionId).enableSliceHandOver();
      return [undefined, []];
    case "platerAcceptSliceHandOver":
      return acceptSliceHandOverResult(request.sessionId, request.plate, request.handover, session(request.sessionId));
    case "platerSliceHandOver": {
      const { sessionId, plate, overrides, allowMixTemp } = request;
      const output = await session(sessionId).sliceProcessed(
        plate,
        overrides,
        allowMixTemp ?? false,
        reportStatus(request.id),
        request.cancel,
      );
      return sliceHandOverResult(sessionId, plate ?? 1, output, session(sessionId));
    }
    case "platerSliceWithProfilesHandOver": {
      const { sessionId, plate, catalog, selection, options, cancel } = request;
      const output = await session(sessionId).sliceWithProfilesProcessed(
        catalogHandleFor(catalog, catalogs),
        selection,
        options,
        reportStatus(request.id),
        cancel,
      );
      return sliceHandOverResult(sessionId, plate ?? 1, output, session(sessionId));
    }
    case "platerLayerHeightProfile": {
      const { sessionId, object, edit, settings } = request;
      const active = session(sessionId);
      const json = JSON.stringify(edit);
      const result = (
        "overrides" in settings
          ? active.editLayerHeightProfile(object, json, settings.overrides)
          : active.editLayerHeightProfileWithProfiles(
              object,
              json,
              catalogHandleFor(settings.catalog, catalogs),
              JSON.stringify([settings.selection, settings.options]),
            )
      ) as { profile: Float64Array<ArrayBuffer>; hasVariableLayer: boolean };
      if (edit.op === "adaptive" || edit.op === "smooth" || edit.op === "reset" || edit.op === "brushAccept")
        dropPlateViewers(sessionId);
      return [result, [result.profile.buffer]];
    }
    case "platerLayerHeightTexture": {
      const texture = session(request.sessionId).layerHeightBrushTexture(request.object);
      return [texture, [texture.buffer]];
    }
    case "platerPaintedFacets":
      return paintedFacets(session(request.sessionId), request.object, request.volume, request.channel);
    case "platerPaintStep":
      return paintStep(
        session(request.sessionId),
        request.object,
        request.volume,
        request.channel,
        JSON.stringify(request.press),
      );
    case "platerSaveProject": {
      const [meta, pixels] = picturePayload(request.pictures);
      return bytesResult(session(request.sessionId).saveProject(request.overrides, meta, pixels));
    }
    case "platerExportGeneric3mf": {
      const [meta, pixels] = picturePayload(request.pictures);
      return bytesResult(session(request.sessionId).exportGeneric3mf(request.overrides, meta, pixels));
    }
    case "platerExportSliced": {
      const [meta, pixels] = picturePayload(request.pictures);
      const ids = request.plateIds ?? [];
      const plates = ids.map((id, index) => [id, request.gcodes?.[index] ?? new Uint8Array()]);
      return bytesResult(session(request.sessionId).exportSlicedFile(request.overrides, plates, meta, pixels));
    }
    case "platerExportSlicedWithProfiles": {
      const { plateIds, gcodes, pictures } = request;
      return bytesResult(
        session(request.sessionId).exportSlicedFileWithProfiles(
          catalogHandleFor(request.catalog, catalogs),
          JSON.stringify([request.selection, request.options]),
          plateIds.map((id, index) => [id, gcodes[index]]),
          picturePayload(pictures),
        ),
      );
    }
    case "platerExportStl":
      return exportStlResult(session(request.sessionId), request.targetsJson, request.selectionJson, request.multiStls);
    case "platerExportDrc":
      return exportDrcResult(
        session(request.sessionId),
        request.targetsJson,
        request.selectionJson,
        request.multiDrcs,
        request.bits,
      );
    case "processExtruderSwitch":
      return [JSON.parse(processExtruderSwitch(request.config)), []];
    case "imexModeTable":
      return [JSON.parse(imexModeTable(request.request)), []];
    case "imexModeTableAction":
      return [JSON.parse(imexModeTableAction(request.table, request.action)), []];
    case "configRules":
    case "configRulePrinterKeys":
    case "configRulePlateFilamentSelectors":
    case "platerConfigRuleSceneFacts":
    case "platerConfigRuleProjectFacts":
      return handleConfigRuleRequest(request, sessions);
    case "platerPurgeMode":
    case "printerPurgeMode":
    case "platerNozzleCount":
    case "printerNozzleCount":
    case "chooseNozzleCount":
    case "platerFlushingVolumes":
      return [handleProjectOption(request, sessions, catalogs), []];
    case "platerSaveProjectWithProfiles":
    case "platerExportGeneric3mfWithProfiles": {
      const { sessionId, catalog, selection, options } = request;
      const [meta, pixels] = picturePayload(request.pictures);
      const pictures = meta !== undefined && pixels !== undefined ? [meta, pixels] : undefined;
      const target = session(sessionId);
      const presetHandle = catalogHandleFor(catalog, catalogs);
      return bytesResult(
        request.kind === "platerSaveProjectWithProfiles"
          ? target.saveProjectWithProfiles(presetHandle, selection, options, pictures)
          : target.exportGeneric3mfWithProfiles(presetHandle, selection, options, pictures),
      );
    }
    case "platerPreview":
      return [activatePlateViewer(request.sessionId, request.plate), []];
    case "platerPlateFilamentGrouping":
      return [JSON.parse(session(request.sessionId).plateFilamentGrouping(request.index)), []];
    case "platerShowsFlushOptions":
      return [session(request.sessionId).showsFlushOptions(request.object), []];
    case "platerWouldSplitLeaveFloatingParts":
      return [session(request.sessionId).wouldSplitLeaveFloatingParts(request.object), []];
    case "platerCanDropObjects":
      return [session(request.sessionId).canDropObjects(Uint32Array.from(request.selection.flat())), []];
    case "platerCanDropParts":
      return [session(request.sessionId).canDropParts(Uint32Array.from(request.parts.flat())), []];
    case "platerSetPlateFilamentGrouping": {
      const { sessionId, index, mode, maps } = request;
      const changed = session(sessionId).setPlateFilamentGrouping(index, mode, maps && Int32Array.from(maps));
      if (changed) dropPlateViewer(sessionId, index + 1);
      return [changed, []];
    }
    case "platerPlateFilamentSequences":
      return [JSON.parse(session(request.sessionId).plateFilamentSequences(request.index)), []];
    case "platerSetPlateFilamentSequences": {
      const { sessionId, index, sequences } = request;
      const changed = session(sessionId).setPlateFilamentSequences(index, sequences);
      if (changed) dropPlateViewer(sessionId, index + 1);
      return [changed, []];
    }
    case "platerPlateSpiralMode":
    case "platerSetPlateSpiralMode":
      return handleSpiralVase(request, sessions, dropPlateViewer);
    case "platerFree":
      for (const [id, geometry] of preparedGeometry) {
        if (id.startsWith(`${request.sessionId}:`)) {
          geometry.free();
          preparedGeometry.delete(id);
        }
      }
      sectionTokens.delete(request.sessionId);
      return handlePlaterQueries(request, sessions);
    case "decodeConfigValues":
    case "encodeConfigValues":
      return handleConfigValues(request);
    case "canExportToolpaths":
    case "viewRange":
    case "viewColors":
    case "prepareViewerTextures":
    case "movesSlider":
    case "movesHigher":
      return handleViewer(request);
    case "exportToolpathsObj":
      return handleViewer(request, (chunk) => self.postMessage({ id: request.id, chunk }, [chunk.buffer]));
    default:
      return [undefined, []];
  }
}
startWorker(handle);
