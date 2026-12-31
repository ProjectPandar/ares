import { expect, type Page } from "@playwright/test";

export type WorkerCounts = { requests: number; answers: number; outstanding: number; validations: number };
type TrafficState = WorkerCounts;

/**
 * An init script counting the engine/rules worker requests posted and their final answers, at the browser's Worker
 * seam (`Worker.prototype.postMessage` and the worker's `message` events, as recalculationHold.ts does). Request ids
 * are per worker; status and chunk events precede a request's final reply and are not answers. A terminated worker
 * drops the requests it still owes. `validations` counts posts whose kind contains `validate`.
 */
export function countWorkerTraffic() {
  const state: TrafficState = { requests: 0, answers: 0, outstanding: 0, validations: 0 };
  const pending = new WeakMap<object, Set<number>>();
  Object.defineProperty(globalThis, "workerTraffic", { value: state });
  const of = (worker: object) => {
    let ids = pending.get(worker);
    if (!ids) {
      ids = new Set<number>();
      pending.set(worker, ids);
    }
    return ids;
  };
  const Base = window.Worker;
  const post = Base.prototype.postMessage;
  Base.prototype.postMessage = function (this: Worker, message: unknown, ...rest: unknown[]) {
    const request = message as { id?: number; kind?: string } | null;
    const id = request?.id;
    if (id !== undefined) {
      const ids = of(this);
      if (!ids.has(id)) {
        ids.add(id);
        state.requests += 1;
        state.outstanding += 1;
        if (typeof request?.kind === "string" && request.kind.toLowerCase().includes("validate"))
          state.validations += 1;
      }
    }
    return post.apply(this, [message, ...rest] as Parameters<Worker["postMessage"]>);
  };
  const terminate = Base.prototype.terminate;
  Base.prototype.terminate = function (this: Worker) {
    const ids = pending.get(this);
    if (ids) {
      state.outstanding -= ids.size;
      ids.clear();
    }
    return terminate.call(this);
  };
  window.Worker = class extends Base {
    constructor(url: string | URL, options?: WorkerOptions) {
      super(url, options);
      this.addEventListener("message", (event: MessageEvent) => {
        const reply = event.data as { id?: number; status?: unknown; chunk?: unknown } | null;
        const id = reply?.id;
        if (id === undefined || (reply && ("status" in reply || "chunk" in reply))) return;
        const ids = pending.get(this);
        if (ids?.delete(id)) {
          state.answers += 1;
          state.outstanding -= 1;
        }
      });
    }
  } as typeof Worker;
}

/** Installs `countWorkerTraffic` before the page's scripts run; call it before the first `page.goto`. */
export async function installWorkerTraffic(page: Page) {
  await page.addInitScript(countWorkerTraffic);
}

export async function workerTraffic(page: Page): Promise<WorkerCounts> {
  return page.evaluate(() => {
    const counts = (globalThis as unknown as { workerTraffic: WorkerCounts }).workerTraffic;
    return {
      requests: counts.requests,
      answers: counts.answers,
      outstanding: counts.outstanding,
      validations: counts.validations,
    };
  });
}

export async function workerRequests(page: Page) {
  return (await workerTraffic(page)).requests;
}

/** Resolves after the page's next animation frame callback (a frame signal, not a fixed time). */
export async function nextFrame(page: Page) {
  await page.evaluate(() => new Promise<void>((resolve) => requestAnimationFrame(() => resolve())));
}

/** Waits until every posted worker request was answered, then lets one frame render the answer. */
export async function workerSettled(page: Page) {
  await nextFrame(page);
  await expect
    .poll(async () => (await workerTraffic(page)).outstanding, { message: "worker requests answered" })
    .toBe(0);
  await nextFrame(page);
}

/** Runs `action` and checks that no new worker request was posted by the time the next frame ran. */
export async function expectNoNewWorkerRequest(page: Page, action: () => Promise<unknown>, message?: string) {
  const before = (await workerTraffic(page)).requests;
  await action();
  await nextFrame(page);
  expect((await workerTraffic(page)).requests, message).toBe(before);
}

/** Waits for a validation request posted after `before`, then for all worker requests to settle. */
export async function waitValidationSettled(page: Page, before: number) {
  await expect
    .poll(async () => (await workerTraffic(page)).validations, { message: "live validation posted" })
    .toBeGreaterThan(before);
  await workerSettled(page);
}
