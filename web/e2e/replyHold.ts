import type { Page } from "@playwright/test";

type Hold = {
  on: boolean;
  deliveries: (() => void)[];
  held: Set<number>;
  workers: Set<number>[];
};

/**
 * An init script that can hold the worker\'s replies to requests of one or more kinds at the browser\'s onmessage seam.
 * The engine answers in order: name every kind whose replies would wait behind the first held one.
 */
export function installReplyHold(kinds: string | string[]) {
  const heldKinds = [kinds].flat();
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
  Object.defineProperty(globalThis, "replyHold", { value: hold });
  const post = Worker.prototype.postMessage;
  Worker.prototype.postMessage = function (this: Worker, message: unknown, ...rest: [never]) {
    const request = message as { id?: number; kind?: string } | null;
    const set = of(this);
    if (request?.id !== undefined && hold.on && heldKinds.includes(request.kind!)) {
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
          if (hold.on && id !== undefined && !(reply && "status" in reply) && set.has(id)) {
            set.delete(id);
            hold.held.delete(id);
            hold.deliveries.push(() => handler(event));
          } else handler(event);
        });
      original.set!.call(this, deliver);
    },
  });
}

/** Holds the replies to the requests made from now on. */
export const holdReplies = (page: Page) =>
  page.evaluate(() => {
    (globalThis as unknown as { replyHold: Hold }).replyHold.on = true;
  });

export const heldReplies = (page: Page) =>
  page.evaluate(() => (globalThis as unknown as { replyHold: Hold }).replyHold.deliveries.length);

export const releaseFirstReply = (page: Page) =>
  page.evaluate(() => {
    const hold = (globalThis as unknown as { replyHold: Hold }).replyHold;
    hold.deliveries.shift()?.();
  });

/** Delivers every held reply; the ones still to come pass through. */
export const releaseReplies = (page: Page) =>
  page.evaluate(() => {
    const hold = (globalThis as unknown as { replyHold: Hold }).replyHold;
    hold.on = false;
    for (const deliver of hold.deliveries.splice(0)) deliver();
  });
