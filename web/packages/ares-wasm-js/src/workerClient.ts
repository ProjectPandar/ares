import type { PresetCatalog } from "./presetCatalog.js";
import type { ObjectTableWorkerRequest } from "./objectTableProtocol.js";
import type { RequestBody, WorkerRequest, WorkerResponse } from "./protocol.js";
import { handoverTransfer } from "./sliceHandover.js";
import type {
  AresSlicerOptions,
  FlushingVolumesRoute,
  LayerHeightProfileEdit,
  LayerHeightProfileSettings,
  ProfileSelection,
  ProfileSliceOptions,
  ProjectPresetSelection,
  SlicingStatus,
  StlFile,
  StlImportOptions,
} from "./types.js";
import type { InstanceQuery } from "./platerSessionHandle.js";
import { SliceFailureError } from "./toolpaths.js";

export type { InstanceQuery };

type Pending = {
  resolve: (value: unknown) => void;
  reject: (error: Error) => void;
  onStatus?: (status: SlicingStatus) => void;
  onChunk?: (chunk: Uint8Array<ArrayBuffer>) => void;
};

/** Request-response transport over the slicer Web Worker. */
export class WorkerClient {
  readonly #worker: Worker;
  readonly #pending = new Map<number, Pending>();
  readonly #ready: Promise<void>;
  readonly #onCrash: ((message: string) => void) | undefined;
  readonly #idleListeners = new Set<() => void>();
  #nextId = 0;
  #crash: string | undefined;

  constructor({ worker, wasmUrl, stepWasmUrl, jsRunnerUrl, onCrash }: AresSlicerOptions) {
    this.#worker = worker;
    this.#onCrash = onCrash;
    worker.onmessage = ({ data }: MessageEvent<WorkerResponse>) => {
      // Statuses of a running request arrive before its response.
      if ("status" in data) {
        this.#pending.get(data.id)?.onStatus?.(data.status);
        return;
      }
      if ("chunk" in data) {
        this.#pending.get(data.id)?.onChunk?.(data.chunk);
        return;
      }
      if ("crash" in data) {
        this.#failAll(data.crash, true);
        return;
      }
      const pending = this.#pending.get(data.id);
      this.#pending.delete(data.id);
      if (data.ok) pending?.resolve(data.value);
      else pending?.reject(new SliceFailureError(data.error, data.failure));
      this.#notifyIdle();
    };
    worker.onerror = (event) => {
      this.#failAll(event.message || "Ares worker failed", true);
    };
    worker.onmessageerror = () => {
      this.#failAll("Ares worker message could not be deserialized", true);
    };
    this.#ready = this.send({
      kind: "init",
      wasmUrl: String(wasmUrl),
      stepWasmUrl: stepWasmUrl === undefined ? undefined : String(stepWasmUrl),
      jsRunnerUrl: jsRunnerUrl === undefined ? undefined : String(jsRunnerUrl),
    }).then(() => undefined);
  }

  #failAll(message: string, notifyCrash: boolean): void {
    const first = this.#crash === undefined;
    if (first) this.#crash = message;
    const error = new Error(message);
    for (const pending of this.#pending.values()) pending.reject(error);
    this.#pending.clear();
    this.#notifyIdle();
    if (notifyCrash && first) this.#onCrash?.(message);
  }

  /** True while any worker request is waiting for its response. */
  get busy(): boolean {
    return this.#pending.size > 0;
  }

  /** Called when the last waiting worker request settles. */
  subscribeIdle(listener: () => void): () => void {
    this.#idleListeners.add(listener);
    return () => {
      this.#idleListeners.delete(listener);
    };
  }

  #notifyIdle() {
    if (this.#pending.size > 0) return;
    for (const listener of [...this.#idleListeners]) listener();
  }

  ready(): Promise<void> {
    return this.#ready;
  }

  async call<T>(
    body: RequestBody,
    onStatus?: (status: SlicingStatus) => void,
    onChunk?: (chunk: Uint8Array<ArrayBuffer>) => void,
    options?: { signal?: AbortSignal },
  ): Promise<T> {
    await this.#ready;
    return this.send<T>(body, onStatus, onChunk, options);
  }

  send<T = unknown>(
    body: RequestBody,
    onStatus?: (status: SlicingStatus) => void,
    onChunk?: (chunk: Uint8Array<ArrayBuffer>) => void,
    options?: { signal?: AbortSignal },
  ): Promise<T> {
    if (this.#crash !== undefined) return Promise.reject(new Error(this.#crash));
    const signal = options?.signal;
    if (signal?.aborted) return Promise.reject(signal.reason);
    const cancel = signal ? new SharedArrayBuffer(4) : undefined;
    const flag = cancel ? new Int32Array(cancel) : undefined;
    const id = this.#nextId++;
    const request = { ...body, id, ...(cancel ? { cancel } : {}) } as WorkerRequest | ObjectTableWorkerRequest;
    const transfer: Transferable[] =
      "inputs" in request
        ? request.inputs.map((input) => input.buffer)
        : "input" in request
          ? request.input instanceof Uint8Array
            ? [request.input.buffer]
            : []
          : [];
    if ((request.kind === "sliceProject" || request.kind === "projectSessionReplace") && request.plugin) {
      transfer.push(request.plugin.wasm.buffer);
    }
    if ("pictures" in request && request.pictures) {
      transfer.push(request.pictures.pixels.buffer);
    }
    if (request.kind === "platerApplySimplifiedMesh") {
      transfer.push(request.vertices.buffer, request.indices.buffer);
    }
    if (request.kind === "platerAcceptSliceHandOver") {
      transfer.push(...handoverTransfer(request.handover));
    }
    if (
      request.kind === "platerEdit" &&
      (request.edit.op === "registerTextFont" ||
        request.edit.op === "addSvgObject" ||
        request.edit.op === "addSvgVolume" ||
        request.edit.op === "changeSvgFile")
    ) {
      transfer.push(request.edit.data.buffer);
    }
    if (request.kind === "catalogExportPresetBundle") {
      transfer.push(...request.bedFiles.map((file) => file.bytes.buffer));
    }
    const answer = new Promise<T>((resolve, reject) => {
      const pending = {
        resolve: (value: unknown) => resolve(value as T),
        reject,
        onStatus,
        onChunk,
      };
      this.#pending.set(id, pending);
      try {
        this.#worker.postMessage(request, transfer);
      } catch (error) {
        this.#pending.delete(id);
        pending.reject(error instanceof Error ? error : new Error(String(error)));
        this.#notifyIdle();
      }
    });
    if (!signal) return answer;
    const stop = () => {
      if (flag) Atomics.store(flag, 0, 1);
    };
    signal.addEventListener("abort", stop, { once: true });
    return answer
      .finally(() => signal.removeEventListener("abort", stop))
      .then(
        (value) => (signal.throwIfAborted(), value),
        (error) => {
          signal.throwIfAborted();
          throw error;
        },
      );
  }

  terminate(): void {
    this.#failAll("Ares worker terminated", false);
    this.#worker.terminate();
  }
}

export function profilePayload(
  input: Uint8Array,
  filename: string,
  catalog: string | number | PresetCatalog,
  selection: ProfileSelection | ProjectPresetSelection,
  options: ProfileSliceOptions,
) {
  const ref = typeof catalog === "string" || typeof catalog === "number" ? catalog : catalog.workerId;
  return {
    input: input.slice(),
    filename,
    ...profileSettingsPayload(ref, selection, options),
  };
}

export function createPlaterRequest(sessionId: number, input: Uint8Array, filename: string) {
  return { kind: "platerCreate", sessionId, input: input.slice(), filename } as const;
}

export function createPlaterWithProfilesRequest(
  sessionId: number,
  input: Uint8Array,
  filename: string,
  catalog: string | PresetCatalog,
  selection: ProfileSelection | ProjectPresetSelection,
  options: ProfileSliceOptions,
) {
  return {
    kind: "platerCreateWithProfiles",
    sessionId,
    ...profilePayload(input, filename, catalog, selection, options),
  } as const;
}

export function profileSettingsPayload<Catalog extends string | number>(
  catalog: Catalog,
  selection: ProfileSelection | ProjectPresetSelection,
  options: ProfileSliceOptions,
) {
  const { signal: _signal, ...request } = options;
  return { catalog, selection: JSON.stringify(selection), options: JSON.stringify(request) };
}

/** A catalog as a request names it: the worker's catalog id, or the catalog JSON. */
export const catalogRef = (catalog: string | { workerId: number }) =>
  typeof catalog === "string" ? catalog : catalog.workerId;

/** The selected-preset fields of a plater request. */
export function presetFields(
  catalog: string | { workerId: number },
  selection: ProfileSelection | ProjectPresetSelection,
  options: ProfileSliceOptions,
) {
  return profileSettingsPayload(catalogRef(catalog), selection, options);
}

export function presetRequest<
  Kind extends
    | "platerProfileSettings"
    | "platerValidateWithProfiles"
    | "platerSaveProjectWithProfiles"
    | "platerExportGeneric3mfWithProfiles"
    | "platerExportSlicedWithProfiles"
    | "platerSliceWithProfiles"
    | "platerSliceWithProfilesHandOver",
>(
  kind: Kind,
  sessionId: number,
  catalog: string | PresetCatalog,
  selection: ProfileSelection | ProjectPresetSelection,
  options: ProfileSliceOptions,
  pictures?: import("./types.js").PlatePictures,
) {
  return {
    kind,
    sessionId,
    ...presetFields(catalog, selection, options),
    ...(pictures ? { pictures } : {}),
  };
}

export function platerOverridesRequest<
  Kind extends "platerCurrentProfiles" | "platerSaveProject" | "platerExportGeneric3mf" | "platerExportSliced",
>(
  kind: Kind,
  sessionId: number,
  overrides: Record<string, string | string[]>,
  pictures?: import("./types.js").PlatePictures,
) {
  return {
    kind,
    sessionId,
    overrides: JSON.stringify(overrides),
    ...(pictures ? { pictures } : {}),
  };
}

export function profileSliceRequest<Kind extends "platerSliceWithProfiles" | "platerSliceWithProfilesHandOver">(
  kind: Kind,
  sessionId: number,
  catalog: string | PresetCatalog,
  selection: ProfileSelection | ProjectPresetSelection,
  options: ProfileSliceOptions,
) {
  const request = presetRequest(kind, sessionId, catalog, selection, options);
  return { ...request, plate: options.plate };
}

export function sliceRequest<Kind extends "platerSlice" | "platerSliceHandOver">(
  kind: Kind,
  sessionId: number,
  plate: number | undefined,
  overrides: Record<string, string | string[]>,
  allowMixTemp = false,
) {
  return { kind, sessionId, plate, overrides: JSON.stringify(overrides), allowMixTemp };
}

export function layerHeightProfileRequest(
  sessionId: number,
  object: number,
  edit: LayerHeightProfileEdit,
  settings: LayerHeightProfileSettings,
) {
  const payload = Array.isArray(settings)
    ? profileSettingsPayload(settings[0].workerId, settings[1], settings[2])
    : { overrides: JSON.stringify(settings) };
  return { kind: "platerLayerHeightProfile", sessionId, object, edit, settings: payload } as const;
}

export function plateTicksRequest(sessionId: number, plate: number, settings?: LayerHeightProfileSettings) {
  if (!settings) return { kind: "platerPlateTicks", sessionId, plate } as const;
  const payload = Array.isArray(settings)
    ? profileSettingsPayload(settings[0].workerId, settings[1], settings[2])
    : { overrides: JSON.stringify(settings) };
  return { kind: "platerPlateTicks", sessionId, plate, settings: payload } as const;
}

export function plateImexModesRequest(sessionId: number, settings?: LayerHeightProfileSettings) {
  if (!settings) return { kind: "platerPlateImexModes", sessionId } as const;
  const payload = Array.isArray(settings)
    ? profileSettingsPayload(settings[0].workerId, settings[1], settings[2])
    : { overrides: JSON.stringify(settings) };
  return { kind: "platerPlateImexModes", sessionId, settings: payload } as const;
}

export function flushingVolumesRequest(sessionId: number, route: FlushingVolumesRoute<PresetCatalog>) {
  const wire = "catalog" in route ? { ...route, catalog: catalogRef(route.catalog) } : route;
  return { kind: "platerFlushingVolumes", sessionId, route: wire } as const;
}

export function stlBatchPayload(files: readonly StlFile[], choices: StlImportOptions) {
  return {
    inputs: files.map(({ bytes }) => bytes.slice()),
    batch: JSON.stringify({ names: files.map(({ name }) => name), ...choices }),
  };
}
