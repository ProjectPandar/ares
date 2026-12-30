import type { PlaterSession, PresetCatalog } from "./wasm/ares_wasm.js";
import { cadTriangleCount, loadScene, loadStepScene } from "./wasm/ares_wasm.js";
import type { WorkerRequest } from "./protocol.js";
import {
  isStepFilename,
  isStepInput,
  parseStepImport,
  readStepGeometry,
  StepModuleLoader,
  stepTriangleCount,
} from "./stepModule.js";
import { handleStepPlaterSource } from "./workerPlaterSource.js";
import { sceneResult } from "./workerScene.js";

const stepLoader = new StepModuleLoader(undefined);

export function setStepWasmUrl(url: string | undefined): void {
  stepLoader.setUrl(url);
}

type StepRequest = Extract<
  WorkerRequest,
  { kind: "cadTriangleCount" | "loadScene" | "platerCreateFromStep" | "platerCreateFromStepWithProfiles" }
>;

export async function handleStepRequest(
  request: StepRequest,
  sessions: Map<number, PlaterSession>,
  catalogs: Map<number, PresetCatalog>,
): Promise<[unknown, Transferable[]]> {
  switch (request.kind) {
    case "cadTriangleCount": {
      if (!isStepInput(request.input)) {
        return [cadTriangleCount(request.input, request.linearDeflection, request.angleDeflection), []];
      }
      const count = await stepTriangleCount(stepLoader, request.input, {
        linearDeflection: request.linearDeflection,
        angleDeflection: request.angleDeflection,
      });
      return [count, []];
    }
    case "loadScene": {
      if (!isStepInput(request.input) && !isStepFilename(request.filename)) {
        return sceneResult(loadScene(request.input, request.filename ?? "model"));
      }
      const geometry = await readStepGeometry(stepLoader, request.input);
      return sceneResult(
        loadStepScene(geometry.namesJson, geometry.points, geometry.triangles, request.filename ?? "model"),
      );
    }
    case "platerCreateFromStep":
    case "platerCreateFromStepWithProfiles": {
      const { options } = parseStepImport(request.stepImport);
      const geometry = await readStepGeometry(stepLoader, request.input, options);
      handleStepPlaterSource(request, geometry, sessions, catalogs);
      return [undefined, []];
    }
  }
}
