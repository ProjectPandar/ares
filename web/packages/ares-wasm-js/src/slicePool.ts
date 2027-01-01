import type { PlaterSession } from "./platerSession.js";
import type { PresetCatalog } from "./presetCatalog.js";
import type { SliceHandOver } from "./sliceHandover.js";
import { SliceFailureError, type SliceResult } from "./toolpaths.js";
import type { ProfileSelection, ProfileSliceOptions, ProjectPresetSelection, SlicingStatus } from "./types.js";
import type { WorkerClient } from "./workerClient.js";
import * as worker from "./workerClient.js";

/** How `sliceAll` slices each plate: the project's presets or a selected profile request. */
export type SliceAllRequest =
  | {
      kind: "profiles";
      catalog: string | PresetCatalog;
      selection: ProfileSelection | ProjectPresetSelection;
      options: ProfileSliceOptions;
    }
  | { kind: "project"; overrides?: Record<string, string | string[]>; allowMixTemp?: boolean };

export type SliceAllAnswer = SliceResult | Error;

export interface SliceAllOptions {
  /** Total engines including the main engine; 1 is today's sequential path. */
  engines: number;
  request: SliceAllRequest;
  /** Name the main engine used at import, for helpers opening the saved project. */
  sourceFilename?: string;
  signal?: AbortSignal;
  /** Receives each status of the plate being sliced, from the main engine or a helper. */
  onStatus?: (plate: number, status: SlicingStatus) => void;
  /** Receives each plate's slice answer, or its slice error, after the main engine accepted a helper result. */
  onPlate: (plate: number, answer: SliceAllAnswer) => void | Promise<void>;
}

type QueueItem = { plate: number; mainOnly: boolean };

type HelperSlot = {
  client: WorkerClient;
  terminated: boolean;
};

function abortError(signal: AbortSignal): Error {
  if (signal.reason instanceof Error) return signal.reason;
  return new DOMException("The slice run was aborted", "AbortError");
}

async function sliceMain(
  session: PlaterSession,
  request: SliceAllRequest,
  plate: number,
  onStatus?: (status: SlicingStatus) => void,
  signal?: AbortSignal,
): Promise<SliceResult> {
  return request.kind === "profiles"
    ? session.sliceWithProfiles(request.catalog, request.selection, { ...request.options, plate, signal }, onStatus)
    : session.slice(plate, request.overrides ?? {}, onStatus, { allowMixTemp: request.allowMixTemp, signal });
}

/** Slices `plates` on the main engine and up to `engines - 1` helper engines, handing every helper result to the main engine. */
export async function sliceAll(
  session: PlaterSession,
  plates: readonly number[],
  { engines, request, sourceFilename, signal, onStatus, onPlate }: SliceAllOptions,
): Promise<void> {
  if (!Number.isInteger(engines) || engines < 1) throw new RangeError("sliceAll engines must be a positive integer");
  if (signal?.aborted) throw abortError(signal);
  const ordered = [...plates];
  if (ordered.length === 0) return;

  if (engines === 1 || ordered.length === 1) {
    for (const plate of ordered) {
      if (signal?.aborted) throw abortError(signal);
      let answer: SliceAllAnswer;
      try {
        answer = await sliceMain(session, request, plate, (status) => onStatus?.(plate, status), signal);
      } catch (error) {
        if (signal?.aborted) throw abortError(signal);
        if (!(error instanceof SliceFailureError)) throw error;
        answer = error;
      }
      if (signal?.aborted) throw abortError(signal);
      await onPlate(plate, answer);
    }
    return;
  }

  const queue: QueueItem[] = ordered.map((plate) => ({ plate, mainOnly: false }));
  const requeued = new Set<number>();
  const helperSlots = new Set<HelperSlot>();
  const pending = new Set<Promise<void>>();
  let outcomes = 0;
  let aborted = false;
  let failure: Error | undefined;
  let wake: (() => void) | undefined;
  let signalListener: (() => void) | undefined;
  let wakeFailure: (() => void) | undefined;
  const failed = new Promise<void>((resolve) => {
    wakeFailure = resolve;
  });

  const notify = () => {
    const next = wake;
    wake = undefined;
    next?.();
    dispatchHelpers();
  };

  const terminateHelpers = () => {
    for (const slot of [...helperSlots]) {
      slot.terminated = true;
      slot.client.terminate();
    }
    helperSlots.clear();
  };

  const setFailure = (error: unknown) => {
    if (failure !== undefined || aborted) return;
    failure = error instanceof Error ? error : new Error(String(error));
    aborted = true;
    terminateHelpers();
    wakeFailure?.();
    notify();
  };

  const deliver = async (plate: number, answer: SliceAllAnswer) => {
    if (aborted) return;
    try {
      await onPlate(plate, answer);
    } catch (error) {
      setFailure(error);
    }
  };

  const waitForWork = () =>
    new Promise<void>((resolve) => {
      wake = resolve;
    });

  const getCatalog = () => {
    if (request.kind !== "profiles") return Promise.resolve(undefined);
    return session.selectionCatalogJson(request.catalog, request.selection);
  };
  const prepared = {
    project:
      request.kind === "profiles"
        ? session.saveProjectWithProfiles(request.catalog, request.selection, request.options)
        : session.saveProject({}),
    catalog: getCatalog(),
    filename: sourceFilename === undefined ? session.sourceFilename() : Promise.resolve(sourceFilename),
  };
  prepared.project.catch(setFailure);
  prepared.catalog.catch(setFailure);
  prepared.filename.catch(setFailure);

  const takeMainItem = () => queue.shift()?.plate;
  const takeHelperItem = () => {
    const index = queue.findIndex((item) => !item.mainOnly);
    return index === -1 ? undefined : queue.splice(index, 1)[0]!.plate;
  };

  const requeueOnce = (plate: number) => {
    if (requeued.has(plate)) return false;
    requeued.add(plate);
    queue.unshift({ plate, mainOnly: true });
    return true;
  };

  const runMain = async () => {
    while (true) {
      if (aborted) return;
      const plate = takeMainItem();
      if (plate === undefined) {
        if (outcomes >= ordered.length) return;
        await waitForWork();
        continue;
      }
      let answer: SliceAllAnswer;
      try {
        answer = await sliceMain(session, request, plate, (status) => onStatus?.(plate, status), signal);
      } catch (error) {
        if (aborted) return;
        if (!(error instanceof SliceFailureError)) {
          setFailure(error);
          return;
        }
        answer = error;
      }
      if (aborted) return;
      await deliver(plate, answer);
      if (aborted) return;
      outcomes += 1;
      notify();
    }
  };

  const runHelper = async (slot: HelperSlot, firstPlate: number) => {
    let plate: number | undefined = firstPlate;
    try {
      const [project, filename, catalog] = await Promise.all([prepared.project, prepared.filename, prepared.catalog]);
      if (aborted) return;
      if (request.kind === "profiles") {
        await slot.client.call(
          worker.createPlaterWithProfilesRequest(0, project, filename, catalog!, request.selection, {
            ...request.options,
            plate: undefined,
          }),
        );
      } else {
        await slot.client.call(worker.createPlaterRequest(0, project, filename));
      }
      await slot.client.call({ kind: "platerEnableSliceHandOver", sessionId: 0 });
      while (plate !== undefined) {
        if (aborted) return;
        const currentPlate = plate;
        let answer: SliceResult;
        let handover: SliceHandOver;
        try {
          const response = await slot.client.call<{ answer: SliceResult; handover: SliceHandOver }>(
            request.kind === "profiles"
              ? worker.profileSliceRequest("platerSliceWithProfilesHandOver", 0, catalog!, request.selection, {
                  ...request.options,
                  plate: currentPlate,
                })
              : worker.sliceRequest(
                  "platerSliceHandOver",
                  0,
                  currentPlate,
                  request.overrides ?? {},
                  request.allowMixTemp,
                ),
            (status) => onStatus?.(currentPlate, status),
            undefined,
            { signal },
          );
          answer = response.answer;
          handover = response.handover;
        } catch (error) {
          if (aborted) return;
          if (error instanceof SliceFailureError) {
            await deliver(plate, error);
            if (aborted) return;
            outcomes += 1;
            notify();
            plate = takeHelperItem();
            continue;
          }
          if (requeueOnce(plate)) {
            notify();
          } else {
            await deliver(plate, error instanceof Error ? error : new Error(String(error)));
            if (aborted) return;
            outcomes += 1;
            notify();
          }
          return;
        }
        if (aborted) return;
        try {
          await session.acceptSliceHandOver(plate, handover);
        } catch (error) {
          setFailure(error);
          return;
        }
        if (aborted) return;
        await deliver(plate, answer);
        if (aborted) return;
        outcomes += 1;
        notify();
        plate = takeHelperItem();
      }
    } catch (error) {
      if (aborted) return;
      if (plate !== undefined && requeueOnce(plate)) notify();
      else setFailure(error);
    } finally {
      if (!slot.terminated) {
        slot.terminated = true;
        slot.client.terminate();
        helperSlots.delete(slot);
      }
      notify();
    }
  };

  const dispatchHelpers = () => {
    while (helperSlots.size < engines - 1) {
      if (aborted) return;
      const plate = takeHelperItem();
      if (plate === undefined) return;
      const client = session.newHelperClient();
      if (!client) {
        queue.unshift({ plate, mainOnly: false });
        setFailure(new Error("sliceAll needs AresSlicer createWorker for more than one engine"));
        return;
      }
      const slot: HelperSlot = { client, terminated: false };
      helperSlots.add(slot);
      const task = runHelper(slot, plate).finally(() => {
        pending.delete(task);
        notify();
      });
      pending.add(task);
    }
  };

  if (signal) {
    signalListener = () => setFailure(abortError(signal));
    signal.addEventListener("abort", signalListener, { once: true });
  }
  const mainTask = runMain().catch(setFailure);
  dispatchHelpers();
  try {
    await Promise.race([mainTask, failed]);
    if (failure !== undefined) throw failure;
    terminateHelpers();
    await Promise.allSettled([...pending]);
    if (failure !== undefined) throw failure;
  } finally {
    if (signal && signalListener) signal.removeEventListener("abort", signalListener);
    terminateHelpers();
  }
}
