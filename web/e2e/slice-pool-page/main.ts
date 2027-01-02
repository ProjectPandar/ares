import {
  AresSlicer,
  SliceFailureError,
  sliceAll,
  type ProfileSelection,
  type ProjectPresetSelection,
  type SliceAllRequest,
  type SliceResult,
} from "@ares-slicer/wasm";
import AresWorker from "@ares-slicer/wasm/worker?worker";
import wasmUrl from "@ares-slicer/wasm/ares_wasm_bg.wasm?url";

type Selection = ProfileSelection | ProjectPresetSelection;
type RequestSpec =
  | { kind: "profiles"; catalogJson: string; selection: Selection }
  | { kind: "project"; overrides?: Record<string, string | string[]>; allowMixTemp?: boolean };
type RunSpec = {
  fixture: string;
  engines: number;
  plates: number[];
  request: RequestSpec;
  move?: [number, number, number, number, number];
  helperProbe?: boolean;
  abortAfter?: number;
};

let catalogText: string | undefined;
async function catalogJson(): Promise<string> {
  catalogText ??= await (await fetch("/system-presets.json")).text();
  return catalogText;
}

async function requestFor(spec: RequestSpec): Promise<SliceAllRequest> {
  if (spec.kind === "project") return { kind: "project", overrides: spec.overrides, allowMixTemp: spec.allowMixTemp };
  return {
    kind: "profiles",
    catalog: spec.catalogJson === "system" ? await catalogJson() : spec.catalogJson,
    selection: spec.selection,
    options: { seed: 0, placement: "none", render_thumbnails: false },
  };
}

const hex = (buffer: ArrayBuffer) =>
  [...new Uint8Array(buffer)].map((byte) => byte.toString(16).padStart(2, "0")).join("");
async function digest(data: BufferSource | string): Promise<string> {
  const bytes = typeof data === "string" ? new TextEncoder().encode(data) : data;
  return hex(await crypto.subtle.digest("SHA-256", bytes));
}
const bytesHash = (bytes: Uint8Array) => digest(bytes.slice().buffer);

async function answerSummary(answer: SliceResult) {
  const tp = answer.toolpaths;
  return {
    gcode: await bytesHash(answer.gcode),
    filename: answer.filename,
    slicedFilename: answer.slicedFilename,
    filenameError: answer.filenameError ?? null,
    pathConflict: answer.pathConflict ?? null,
    gcodeCheckResult: answer.gcodeCheckResult,
    primeTowerOutside: answer.primeTowerOutside,
    warnings: answer.warnings,
    toolpaths: tp
      ? {
          vertexCount: tp.vertexCount,
          optionTypes: tp.optionTypes,
          visibleOptions: tp.visibleOptions,
          viewTypes: tp.viewTypes,
          spiralVaseMode: tp.spiralVaseMode,
          filamentLegend: tp.filamentLegend,
          estimation: tp.estimation,
          customGcodeOverview: tp.customGcodeOverview,
          travelsTime: tp.travelsTime,
          estimatedTime: tp.estimatedTime,
          values: await bytesHash(new Uint8Array(tp.values.buffer)),
          ids: await bytesHash(new Uint8Array(tp.ids.buffer)),
          tags: await bytesHash(new Uint8Array(tp.tags.buffer)),
          options: await bytesHash(new Uint8Array(tp.options.buffer)),
          colors: await bytesHash(new Uint8Array(tp.colors.buffer)),
          moveTypeCounts: await bytesHash(new Uint8Array(tp.moveTypeCounts.buffer)),
          roleColors: await bytesHash(new Uint8Array(tp.roleColors.buffer)),
          optionColors: await bytesHash(new Uint8Array(tp.optionColors.buffer)),
          layerZs: await bytesHash(new Uint8Array(tp.layerZs.buffer)),
          layerTimes: await bytesHash(new Uint8Array(tp.layerTimes.buffer)),
          extrusionRoles: await bytesHash(new Uint8Array(tp.extrusionRoles.buffer)),
          extrusionRoleTimes: await bytesHash(new Uint8Array(tp.extrusionRoleTimes.buffer)),
          heightsWidths: await bytesHash(new Uint8Array(tp.heightsWidths.buffer)),
          segmentPositions: await bytesHash(new Uint8Array(tp.segmentPositions.buffer)),
          segmentAngles: await bytesHash(new Uint8Array(tp.segmentAngles.buffer)),
          centerOfMass: {
            count: tp.centerOfMass.count,
            headers: await bytesHash(new Uint8Array(tp.centerOfMass.headers.buffer)),
            boxes: await bytesHash(new Uint8Array(tp.centerOfMass.boxes.buffer)),
            boxFlags: await bytesHash(new Uint8Array(tp.centerOfMass.boxFlags.buffer)),
            sums: await bytesHash(new Uint8Array(tp.centerOfMass.sums.buffer)),
            names: tp.centerOfMass.names,
          },
        }
      : null,
  };
}

function errorSummary(error: Error) {
  const failure = error instanceof SliceFailureError ? error : undefined;
  return {
    name: error.name,
    message: error.message,
    warnings: failure?.warnings ?? [],
    target: failure?.target ?? null,
    bedFilament: failure?.bedFilament ?? null,
    placement: failure?.placement ?? null,
    validation: failure?.validation ?? false,
  };
}

async function previewSummary(
  slicer: AresSlicer,
  session: Awaited<ReturnType<AresSlicer["createPlaterSession"]>>,
  plate: number,
  answer: SliceResult,
) {
  const tp = answer.toolpaths;
  if (!tp) return null;
  const active = await session.preview(plate);
  const top = Math.max(0, tp.layerZs.length - 1);
  const roles = 0xffffffff;
  const options = tp.visibleOptions;
  const range = await slicer.viewRange([0, top], roles, options);
  const views: Record<string, { colors: string; range: string }> = {};
  for (const view of ["FeatureType", "ColorPrint"]) {
    const value = await slicer.viewColors(view, roles, options);
    views[view] = { colors: await bytesHash(value.colors), range: JSON.stringify(value.range) };
  }
  return { active, range, views };
}

async function createRun(spec: RunSpec) {
  let helperWorkers = 0;
  const slicer = new AresSlicer({
    worker: new AresWorker(),
    wasmUrl,
    createWorker: () => {
      helperWorkers += 1;
      return spec.helperProbe
        ? new Worker(new URL("/probe-worker.js", location.href), { type: "module" })
        : new AresWorker();
    },
    ...(spec.helperProbe ? { helperWasmUrl: new URL("/probe.wasm", location.href).href } : {}),
  });
  const bytes = new Uint8Array(await (await fetch(`/${spec.fixture}`)).arrayBuffer());
  const session = await slicer.createPlaterSession(bytes, spec.fixture);
  if (spec.move) {
    const [object, instance, dx, dy, dz] = spec.move;
    await session.translate(object, instance, [dx, dy, dz]);
  }
  return { slicer, session, helperWorkers: () => helperWorkers };
}

async function runPool(spec: RunSpec, keep = false) {
  const run = await createRun(spec);
  const request = await requestFor(spec.request);
  const answers = new Map<number, SliceResult | Error>();
  const order: number[] = [];
  let abortMessage: string | undefined;
  const controller = new AbortController();
  const onPlate = (plate: number, answer: SliceResult | Error) => {
    answers.set(plate, answer);
    order.push(plate);
    if (spec.abortAfter !== undefined && order.length === spec.abortAfter) controller.abort();
  };
  try {
    await sliceAll(run.session, spec.plates, {
      engines: spec.engines,
      request,
      signal: controller.signal,
      onPlate,
    });
  } catch (error) {
    abortMessage = (error as Error).message;
  }
  const plates: Record<string, unknown> = {};
  for (const plate of spec.plates) {
    const answer = answers.get(plate);
    if (answer === undefined) continue;
    if (answer instanceof Error) {
      plates[plate] = { ok: false, error: errorSummary(answer) };
      continue;
    }
    const preview = await previewSummary(run.slicer, run.session, plate, answer);
    plates[plate] = { ok: true, answer: await answerSummary(answer), preview };
  }
  const results = spec.plates.flatMap((plate) => {
    const answer = answers.get(plate);
    return answer instanceof Error || answer === undefined ? [] : [{ plate, gcode: answer.gcode }];
  });
  let exportSliced: string | undefined;
  if (results.length > 0) {
    const bytes = await run.session.exportSlicedFile(
      results.map(({ plate }) => plate),
      results.map(({ gcode }) => gcode),
    );
    exportSliced = await bytesHash(bytes);
  }
  if (keep) {
    activeRun = run;
  } else {
    run.slicer.terminate();
  }
  return {
    order,
    plates,
    exportSliced,
    abortMessage,
    helperWorkers: run.helperWorkers(),
  };
}

type ActiveRun = Awaited<ReturnType<typeof createRun>>;
let activeRun: ActiveRun | undefined;

async function abortThenNext(spec: RunSpec) {
  const result = await runPool(spec, true);
  const answeredAtAbort = result.order.length;
  await new Promise((resolve) => setTimeout(resolve, 1000));
  const lateAnswers = result.order.length - answeredAtAbort;
  const active = activeRun!;
  const request = await requestFor(spec.request);
  const next: number[] = [];
  await sliceAll(active.session, [spec.plates[0]!], {
    engines: 1,
    request,
    onPlate: (plate, answer) => {
      next.push(answer instanceof Error ? -1 : plate);
    },
  });
  active.slicer.terminate();
  activeRun = undefined;
  return { ...result, lateAnswers, next };
}

Object.assign(window, {
  pool: { poolRun: runPool, poolAbort: abortThenNext },
});
document.querySelector("output")!.textContent = "ready";
