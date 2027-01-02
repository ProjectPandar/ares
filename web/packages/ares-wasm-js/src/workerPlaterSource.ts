import {
  PlaterSession,
  type PresetCatalog,
  createPlaterSessionWithProfiles,
  createPlaterSessionFromStep,
  createPlaterSessionFromStepWithProfiles,
  createPlaterSessionFromStlFiles,
  createPlaterSessionFromStlFilesWithProfiles,
  createPlaterSessionFromModelFileWithProfiles,
  createPlaterSessionEmptyWithProfiles,
  createPlaterSessionFromModelFiles,
  createPlaterSessionFromModelFilesWithProfiles,
  createFlowRateCalibrationSession,
  createMaxFlowCalibrationSession,
  createCorneringCalibrationSession,
  createInputShapingCalibrationSession,
  createVfaCalibrationSession,
  createPressureAdvanceCalibrationSession,
  createRetractionCalibrationSession,
  createTemperatureCalibrationSession,
} from "./wasm/ares_wasm.js";
import type { WorkerRequest } from "./protocol.js";
import { freeSnapshots, sessionFor } from "./platerEdit.js";
import { catalogHandleFor } from "./workerCatalog.js";
import { dropPlateViewers } from "./workerViewer.js";
import type { StepGeometryData } from "./stepModule.js";

function replaceSession(sessions: Map<number, PlaterSession>, sessionId: number, next: PlaterSession) {
  if (sessions.has(sessionId)) {
    dropPlateViewers(sessionId);
    freeSnapshots(sessionId);
    sessions.get(sessionId)?.free();
  }
  sessions.set(sessionId, next);
}

type Request = Extract<
  WorkerRequest,
  {
    kind:
      | "platerCreate"
      | "platerCreateWithProfiles"
      | "platerCreateFromModelFileWithProfiles"
      | "platerCreateEmptyWithProfiles"
      | "platerCreateFromModelFiles"
      | "platerCreateFromModelFilesWithProfiles"
      | "platerCreateTemperatureCalibration"
      | "platerCreatePressureAdvanceCalibration"
      | "platerCreateFlowRateCalibration"
      | "platerCreateRetractionCalibration"
      | "platerCreateMaxFlowCalibration"
      | "platerCreateCorneringCalibration"
      | "platerCreateInputShapingCalibration"
      | "platerCreateVfaCalibration"
      | "platerCreateFromStlFiles"
      | "platerCreateFromStlFilesWithProfiles"
      | "platerProfileSettings";
  }
>;

export function handlePlaterSource(
  request: Request,
  sessions: Map<number, PlaterSession>,
  catalogs: Map<number, PresetCatalog>,
): unknown {
  switch (request.kind) {
    case "platerCreate":
      replaceSession(sessions, request.sessionId, new PlaterSession(request.input, request.filename));
      return;
    case "platerCreateWithProfiles": {
      const { sessionId, input, filename, catalog, selection, options } = request;
      replaceSession(
        sessions,
        sessionId,
        createPlaterSessionWithProfiles(input, filename, catalogHandleFor(catalog, catalogs), selection, options),
      );
      return;
    }
    case "platerCreateFromModelFileWithProfiles": {
      const { sessionId, input, filename, decisions, catalog, selection, options } = request;
      replaceSession(
        sessions,
        sessionId,
        createPlaterSessionFromModelFileWithProfiles(
          input,
          JSON.stringify({ filename, decisions, options }),
          catalogHandleFor(catalog, catalogs),
          selection,
        ),
      );
      return;
    }
    case "platerCreateEmptyWithProfiles": {
      const { sessionId, catalog, selection, options } = request;
      replaceSession(
        sessions,
        sessionId,
        createPlaterSessionEmptyWithProfiles(catalogHandleFor(catalog, catalogs), selection, options),
      );
      return;
    }
    case "platerCreateFromModelFiles":
      replaceSession(sessions, request.sessionId, createPlaterSessionFromModelFiles(request.inputs, request.batch));
      return;
    case "platerCreateFromModelFilesWithProfiles": {
      const { sessionId, inputs, batch, catalog, selection, options } = request;
      replaceSession(
        sessions,
        sessionId,
        createPlaterSessionFromModelFilesWithProfiles(
          inputs,
          batch,
          catalogHandleFor(catalog, catalogs),
          selection,
          options,
        ),
      );
      return;
    }
    case "platerCreateTemperatureCalibration": {
      const { sessionId, input, filename, catalog, selection, options, start, end, resize, testModel } = request;
      replaceSession(
        sessions,
        sessionId,
        createTemperatureCalibrationSession(
          input,
          filename,
          catalogHandleFor(catalog, catalogs),
          JSON.stringify({
            selection_json: selection,
            options_json: options,
            start,
            end,
            resize,
            test_model: testModel,
          }),
        ),
      );
      return;
    }
    case "platerCreatePressureAdvanceCalibration": {
      const {
        sessionId,
        input,
        filename,
        catalog,
        selection,
        options,
        start,
        end,
        step,
        mode,
        printNumbers,
        accelerations,
        speeds,
      } = request;
      replaceSession(
        sessions,
        sessionId,
        createPressureAdvanceCalibrationSession(
          input,
          filename,
          catalogHandleFor(catalog, catalogs),
          JSON.stringify({
            selection_json: selection,
            options_json: options,
            start,
            end,
            step,
            mode,
            print_numbers: printNumbers,
            accelerations,
            speeds,
          }),
        ),
      );
      return;
    }
    case "platerCreateFlowRateCalibration": {
      const { sessionId, input, filename, catalog, selection, options, linear, pass, pattern } = request;
      replaceSession(
        sessions,
        sessionId,
        createFlowRateCalibrationSession(
          input,
          filename,
          catalogHandleFor(catalog, catalogs),
          JSON.stringify({
            selection_json: selection,
            options_json: options,
            linear,
            pass,
            pattern,
          }),
        ),
      );
      return;
    }
    case "platerCreateRetractionCalibration": {
      const { sessionId, input, filename, catalog, selection, options, start, end, step } = request;
      replaceSession(
        sessions,
        sessionId,
        createRetractionCalibrationSession(
          input,
          filename,
          catalogHandleFor(catalog, catalogs),
          JSON.stringify({
            selection_json: selection,
            options_json: options,
            start,
            end,
            step,
          }),
        ),
      );
      return;
    }
    case "platerCreateMaxFlowCalibration": {
      const { sessionId, input, filename, catalog, selection, options, start, end, step } = request;
      replaceSession(
        sessions,
        sessionId,
        createMaxFlowCalibrationSession(
          input,
          filename,
          catalogHandleFor(catalog, catalogs),
          JSON.stringify({
            selection_json: selection,
            options_json: options,
            start,
            end,
            step,
          }),
        ),
      );
      return;
    }
    case "platerCreateVfaCalibration": {
      const { sessionId, input, filename, catalog, selection, options, start, end, step, vfaLayerHeight, resize } =
        request;
      replaceSession(
        sessions,
        sessionId,
        createVfaCalibrationSession(
          input,
          filename,
          catalogHandleFor(catalog, catalogs),
          JSON.stringify({
            selection_json: selection,
            options_json: options,
            start,
            end,
            step,
            vfa_layer_height: vfaLayerHeight,
            resize,
          }),
        ),
      );
      return;
    }
    case "platerCreateCorneringCalibration": {
      const { sessionId, input, filename, catalog, selection, options, ...params } = request;
      replaceSession(
        sessions,
        sessionId,
        createCorneringCalibrationSession(
          input,
          filename,
          catalogHandleFor(catalog, catalogs),
          JSON.stringify({ selection_json: selection, options_json: options, ...params }),
        ),
      );
      return;
    }
    case "platerCreateInputShapingCalibration": {
      const { sessionId, input, filename, catalog, selection, options, ...params } = request;
      replaceSession(
        sessions,
        sessionId,
        createInputShapingCalibrationSession(
          input,
          filename,
          catalogHandleFor(catalog, catalogs),
          JSON.stringify({ selection_json: selection, options_json: options, ...params }),
        ),
      );
      return;
    }
    case "platerCreateFromStlFiles":
      replaceSession(sessions, request.sessionId, createPlaterSessionFromStlFiles(request.inputs, request.batch));
      return;
    case "platerCreateFromStlFilesWithProfiles": {
      const { sessionId, inputs, batch, catalog, selection, options } = request;
      replaceSession(
        sessions,
        sessionId,
        createPlaterSessionFromStlFilesWithProfiles(
          inputs,
          batch,
          catalogHandleFor(catalog, catalogs),
          selection,
          options,
        ),
      );
      return;
    }
    case "platerProfileSettings": {
      const { sessionId, catalog, selection, options } = request;
      return JSON.parse(
        sessionFor(sessionId, sessions).profileSettings(catalogHandleFor(catalog, catalogs), selection, options),
      );
    }
  }
}

type StepSourceRequest = Extract<WorkerRequest, { kind: "platerCreateFromStep" | "platerCreateFromStepWithProfiles" }>;

export function handleStepPlaterSource(
  request: StepSourceRequest,
  geometry: StepGeometryData,
  sessions: Map<number, PlaterSession>,
  catalogs: Map<number, PresetCatalog>,
): void {
  if (request.kind === "platerCreateFromStep") {
    replaceSession(
      sessions,
      request.sessionId,
      createPlaterSessionFromStep(geometry.namesJson, geometry.points, geometry.triangles, request.stepImport),
    );
    return;
  }
  const { sessionId, stepImport, catalog, selection, options } = request;
  replaceSession(
    sessions,
    sessionId,
    createPlaterSessionFromStepWithProfiles(
      geometry.namesJson,
      geometry.points,
      geometry.triangles,
      JSON.stringify({ stepImport, selection, options }),
      catalogHandleFor(catalog, catalogs),
    ),
  );
}
