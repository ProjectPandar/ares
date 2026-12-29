import type { WorkerResponse } from "./protocol.js";

/** Posts each slicing status of request `id` to the client before the request's response. */
export function reportStatus(id: number) {
  return (percent: number, text: string) =>
    self.postMessage({ id, status: { percent, text } } satisfies WorkerResponse);
}
