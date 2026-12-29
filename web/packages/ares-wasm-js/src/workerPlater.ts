/// <reference lib="webworker" />
import { processExtruderSwitch, type PlaterSession } from "./wasm/ares_wasm.js";
import { currentProfiles } from "./archiveImport.js";
import { freeSnapshots, handlePlaterEdit, handlePlaterSnapshots, sessionFor } from "./platerEdit.js";
import type { PlaterWorkerRequest } from "./platerRequestProtocol.js";
import type { WorkerRequest, WorkerResponse } from "./protocol.js";
import { catalogFor, catalogHandleFor } from "./workerCatalog.js";
import { bytesResult, exportStlResult } from "./workerExport.js";
import { handleLayerHeightProfile } from "./workerLayerHeight.js";
import { paintedFacets } from "./workerPaint.js";
import { handlePlaterSource } from "./workerPlaterSource.js";
import { handleProjectOption } from "./workerProjectOptions.js";
import { sceneResult } from "./workerScene.js";
import { handleSpiralVase } from "./workerSpiralVase.js";
import {
  activatePlateViewer,
  dropPlateViewer,
  dropPlateViewers,
  keepPlateViewer,
  processedResult,
} from "./workerViewer.js";
import type { PlaterClipboard, PresetCatalog } from "./wasm/ares_wasm.js";

declare const self: DedicatedWorkerGlobalScope;

type PlaterKind = PlaterWorkerRequest["kind"];
export type PlaterRequest = Extract<WorkerRequest, { kind: PlaterKind }>;

export type PlaterDeps = {
  sessions: Map<number, PlaterSession>;
  catalogs: Map<number, PresetCatalog>;
  platerClipboard: () => PlaterClipboard;
};

const PLATER_KINDS: ReadonlySet<string> = new Set([
  "chooseNozzleCount",
  "platerAbsoluteRotation",
  "platerArrangeSettings",
  "platerBoundingSphere",
  "platerCanDropObjects",
  "platerCanDropParts",
  "platerCreate",
  "platerCreateFromStep",
  "platerCreateFromStepWithProfiles",
  "platerCreateFromStlFiles",
  "platerCreateFromStlFilesWithProfiles",
  "platerCreateWithProfiles",
  "platerCurrentProfiles",
  "platerDropSnapshots",
  "platerEdit",
  "platerExportGeneric3mf",
  "platerExportGeneric3mfWithProfiles",
  "platerExportSliced",
  "platerExportStl",
  "platerFlushingVolumes",
  "platerFree",
  "platerInstanceFrame",
  "platerInvalidValues",
  "platerLayOnFacePlanes",
  "platerLayerHeightProfile",
  "platerLayerHeightTexture",
  "platerLoadSnapshot",
  "platerNozzleCount",
  "platerPaintedFacets",
  "platerPlateFilamentGrouping",
  "platerPlateFilamentSequences",
  "platerPlateSpiralMode",
  "platerPlateTicks",
  "platerPreview",
  "platerProfileSettings",
  "platerPurgeMode",
  "platerSaveProject",
  "platerSaveProjectWithProfiles",
  "platerScaleAndSize",
  "platerScene",
  "platerSetInstalledVendors",
  "platerSetPlateFilamentGrouping",
  "platerSetPlateFilamentSequences",
  "platerSetPlateSpiralMode",
  "platerShownArrangeSettings",
  "platerShowsFlushOptions",
  "platerSlice",
  "platerSliceWithProfiles",
  "platerTakeSnapshot",
  "platerWouldSplitLeaveFloatingParts",
  "printerNozzleCount",
  "printerPurgeMode",
  "processExtruderSwitch",
]);

export function isPlaterRequest(request: WorkerRequest): request is PlaterRequest {
  return PLATER_KINDS.has(request.kind);
}

/** Posts each slicing status of request `id` to the client before the request's response. */
function reportStatus(id: number) {
  return (percent: number, text: string) =>
    self.postMessage({ id, status: { percent, text } } satisfies WorkerResponse);
}

export async function handlePlater(
  request: PlaterRequest,
  { sessions, catalogs, platerClipboard }: PlaterDeps,
): Promise<[unknown, Transferable[]]> {
  const session = (id: number) => sessionFor(id, sessions);
  switch (request.kind) {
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
      return sceneResult(session(request.sessionId).scene());
    case "platerLayOnFacePlanes":
      return [JSON.parse(session(request.sessionId).layOnFacePlanes(request.object, request.instance)), []];
    case "platerInvalidValues":
      return [JSON.parse(session(request.sessionId).invalidValues()), []];
    case "platerPlateTicks":
      return [JSON.parse(session(request.sessionId).plateTicks(request.plate)), []];
    case "platerEdit":
      return handlePlaterEdit(request, sessions, platerClipboard);
    case "platerTakeSnapshot":
    case "platerLoadSnapshot":
    case "platerDropSnapshots":
      return handlePlaterSnapshots(request, sessions);
    case "platerArrangeSettings": {
      const active = session(request.sessionId);
      const settings = {
        defaults: JSON.parse(active.defaultArrangeSettings()),
        key: active.arrangeSettingsKey(),
        showsCalibrationRegion: active.showsCalibrationRegion(),
      };
      return [settings, []];
    }
    case "platerShownArrangeSettings":
      return [JSON.parse(session(request.sessionId).shownArrangeSettings(JSON.stringify(request.settings))), []];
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
        await session(request.sessionId).sliceProcessed(request.plate, request.overrides, reportStatus(request.id)),
      );
      keepPlateViewer(request.sessionId, request.plate);
      return result;
    }
    case "platerSliceWithProfiles": {
      const { sessionId, plate, catalog, selection, options } = request;
      const result = processedResult(
        await session(sessionId).sliceWithProfilesProcessed(
          catalogHandleFor(catalog, catalogs),
          selection,
          options,
          reportStatus(request.id),
        ),
      );
      keepPlateViewer(sessionId, plate);
      return result;
    }
    case "platerLayerHeightProfile":
      return handleLayerHeightProfile(request, session(request.sessionId), catalogs, dropPlateViewers);
    case "platerLayerHeightTexture": {
      const texture = session(request.sessionId).layerHeightBrushTexture(request.object);
      return [texture, [texture.buffer]];
    }
    case "platerPaintedFacets":
      return paintedFacets(session(request.sessionId), request.object, request.volume);
    case "platerSaveProject":
      return bytesResult(session(request.sessionId).saveProject(request.overrides));
    case "platerExportGeneric3mf":
      return bytesResult(session(request.sessionId).exportGeneric3mf(request.overrides));
    case "platerExportSliced":
      return bytesResult(
        session(request.sessionId).exportSlicedFile(request.overrides, JSON.stringify(request.plateIds ?? [])),
      );
    case "platerExportStl":
      return exportStlResult(session(request.sessionId), request.targetsJson, request.selectionJson, request.multiStls);
    case "processExtruderSwitch":
      return [JSON.parse(processExtruderSwitch(request.config)), []];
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
      const target = session(sessionId);
      return bytesResult(
        request.kind === "platerSaveProjectWithProfiles"
          ? target.saveProjectWithProfiles(catalogHandleFor(catalog, catalogs), selection, options)
          : target.exportGeneric3mfWithProfiles(catalogHandleFor(catalog, catalogs), selection, options),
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
    case "platerMeasureOpen":
      return [
        JSON.parse(
          session(request.sessionId).measureOpen(
            Uint32Array.from(request.selected),
            request.useInches,
            request.selectionMode,
          ),
        ),
        [],
      ];
    case "platerMeasureClose":
      session(request.sessionId).measureClose();
      return [undefined, []];
    case "platerMeasureState":
      return [JSON.parse(session(request.sessionId).measureState()), []];
    case "platerMeasureSetSelection":
      return [
        JSON.parse(
          session(request.sessionId).measureSetSelection(Uint32Array.from(request.selected), request.selectionMode),
        ),
        [],
      ];
    case "platerMeasureSetInches":
      return [JSON.parse(session(request.sessionId).measureSetInches(request.useInches)), []];
    case "platerMeasurePick":
      return [
        JSON.parse(
          session(request.sessionId).measurePick(
            Uint32Array.from(request.target),
            request.face,
            Float64Array.from(request.point),
            request.pointSelection ?? false,
          ),
        ),
        [],
      ];
    case "platerMeasureHover":
      return [
        JSON.parse(
          session(request.sessionId).measureHover(
            Uint32Array.from(request.target),
            request.face,
            Float64Array.from(request.point),
          ),
        ),
        [],
      ];
    case "platerMeasurePickCenter":
      return [JSON.parse(session(request.sessionId).measurePickCenter(request.slot)), []];
    case "platerMeasureReset":
      return [JSON.parse(session(request.sessionId).measureReset(request.which)), []];
    case "platerMeasureEscape":
      return [JSON.parse(session(request.sessionId).measureEscape()), []];
    case "platerFree":
      dropPlateViewers(request.sessionId);
      freeSnapshots(request.sessionId);
      sessions.get(request.sessionId)?.free();
      sessions.delete(request.sessionId);
      return [undefined, []];
  }
}
