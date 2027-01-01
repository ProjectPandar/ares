import type { Page } from "@playwright/test";

type WorkerTraffic = { posted: Set<number>; held: Set<number> };
type RecalculationHold = {
  on: boolean;
  workers: WorkerTraffic[];
  deliveries: (() => void)[];
  outstanding: () => number;
};

/**
 * An init script that holds, at the browser's Worker seam, the replies to the `recalculateFlushingVolumes` requests
 * and the colour slot edits (`platerEdit` / `editFilamentSlots`) posted while `hold.on` is set, and delivers them
 * in order once released. Other worker traffic is untouched. It also counts the requests whose replies are neither
 * delivered nor held; ids are per worker.
 */
export function holdRecalculationReplies() {
  const traffic = new WeakMap<Worker, WorkerTraffic>();
  const hold: RecalculationHold = {
    on: false,
    workers: [],
    deliveries: [],
    outstanding: () => hold.workers.reduce((count, { posted }) => count + posted.size, 0),
  };
  const of = (worker: Worker) => {
    let entry = traffic.get(worker);
    if (!entry) {
      entry = { posted: new Set(), held: new Set() };
      traffic.set(worker, entry);
      hold.workers.push(entry);
    }
    return entry;
  };
  Object.defineProperty(globalThis, "recalculationHold", { value: hold });
  const post = Worker.prototype.postMessage;
  Worker.prototype.postMessage = function (this: Worker, message: unknown, ...rest: [never]) {
    const request = message as {
      id?: number;
      kind?: string;
      edit?: { op?: string; edit?: { kind?: string } };
    } | null;
    if (request?.id !== undefined) {
      const entry = of(this);
      entry.posted.add(request.id);
      if (
        hold.on &&
        (request.kind === "recalculateFlushingVolumes" ||
          (request.kind === "platerEdit" &&
            request.edit?.op === "editFilamentSlots" &&
            (request.edit?.edit?.kind === "colour" || request.edit?.edit?.kind === "colour_keep_flush")))
      )
        entry.held.add(request.id);
    }
    return post.call(this, message, ...rest);
  };
  // A terminated worker answers nothing more.
  const terminate = Worker.prototype.terminate;
  Worker.prototype.terminate = function (this: Worker) {
    of(this).posted.clear();
    terminate.call(this);
  };
  const original = Object.getOwnPropertyDescriptor(Worker.prototype, "onmessage")!;
  Object.defineProperty(Worker.prototype, "onmessage", {
    ...original,
    set(this: Worker, handler: ((event: MessageEvent) => void) | null) {
      const entry = of(this);
      const deliver =
        handler &&
        ((event: MessageEvent) => {
          const reply = event.data as { id?: number; status?: unknown } | null;
          const id = reply?.id;
          // A status message precedes its request's reply.
          if (id !== undefined && !(reply && "status" in reply)) entry.posted.delete(id);
          if (id !== undefined && entry.held.has(id)) hold.deliveries.push(() => handler(event));
          else handler(event);
        });
      original.set!.call(this, deliver);
    },
  });
}

type Hold = { recalculationHold: RecalculationHold };

export const holdRecalculations = (page: Page) =>
  page.evaluate(() => {
    (globalThis as unknown as Hold).recalculationHold.on = true;
  });

export const heldRecalculations = (page: Page) =>
  page.evaluate(() => (globalThis as unknown as Hold).recalculationHold.deliveries.length);

/** The worker requests whose replies are neither delivered nor held. */
export const outstandingRequests = (page: Page) =>
  page.evaluate(() => (globalThis as unknown as Hold).recalculationHold.outstanding());

export const releaseRecalculations = (page: Page) =>
  page.evaluate(() => {
    const hold = (globalThis as unknown as Hold).recalculationHold;
    hold.on = false;
    for (const { held } of hold.workers) held.clear();
    for (const deliver of hold.deliveries.splice(0)) deliver();
  });
