import type { Page } from "@playwright/test";

type Hold = {
  on: boolean;
  deliveries: (() => void)[];
  held: Set<number>;
  workers: Set<number>[];
};

/** Holds `platerApplyConfigChange` worker replies at the browser's onmessage seam until released. */
export function holdApplyConfigReplies() {
  const heldByWorker = new WeakMap<Worker, Set<number>>();
  const hold: Hold = { on: false, deliveries: [], held: new Set(), workers: [] };
  const of = (worker: Worker) => {
    let set = heldByWorker.get(worker);
    if (!set) {
      set = new Set();
      heldByWorker.set(worker, set);
      hold.workers.push(set);
    }
    return set;
  };
  Object.defineProperty(globalThis, "applyConfigHold", { value: hold });
  const post = Worker.prototype.postMessage;
  Worker.prototype.postMessage = function (this: Worker, message: unknown, ...rest: [never]) {
    const request = message as { id?: number; kind?: string } | null;
    const set = of(this);
    if (request?.id !== undefined && hold.on && request.kind === "platerApplyConfigChange") {
      set.add(request.id);
      hold.held.add(request.id);
    }
    return post.call(this, message, ...rest);
  };
  const original = Object.getOwnPropertyDescriptor(Worker.prototype, "onmessage")!;
  Object.defineProperty(Worker.prototype, "onmessage", {
    ...original,
    set(this: Worker, handler: ((event: MessageEvent) => void) | null) {
      const set = of(this);
      const deliver =
        handler &&
        ((event: MessageEvent) => {
          const reply = event.data as { id?: number; status?: unknown } | null;
          const id = reply?.id;
          if (id !== undefined && !(reply && "status" in reply) && set.has(id)) {
            set.delete(id);
            hold.held.delete(id);
            hold.deliveries.push(() => handler(event));
          } else handler(event);
        });
      original.set!.call(this, deliver);
    },
  });
}

export const holdApplyConfigChanges = (page: Page) =>
  page.evaluate(() => {
    (globalThis as unknown as { applyConfigHold: Hold }).applyConfigHold.on = true;
  });

export const heldApplyConfigReplies = (page: Page) =>
  page.evaluate(() => (globalThis as unknown as { applyConfigHold: Hold }).applyConfigHold.deliveries.length);

export const releaseFirstApplyConfig = (page: Page) =>
  page.evaluate(() => {
    const hold = (globalThis as unknown as { applyConfigHold: Hold }).applyConfigHold;
    hold.deliveries.shift()?.();
  });

export const releaseHeldApplyConfigs = (page: Page) =>
  page.evaluate(() => {
    const hold = (globalThis as unknown as { applyConfigHold: Hold }).applyConfigHold;
    hold.on = false;
    for (const deliver of hold.deliveries.splice(0)) deliver();
  });
