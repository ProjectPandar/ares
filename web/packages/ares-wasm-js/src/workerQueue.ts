/// <reference lib="webworker" />
import type { WorkerRequest, WorkerResponse } from "./protocol.js";
import { crash, trapped } from "./workerCrash.js";
import { errorMessage, failureOf, postResponse } from "./workerErrors.js";

declare const self: DedicatedWorkerGlobalScope;

export function startWorker(handle: (request: WorkerRequest) => Promise<[unknown, Transferable[]]>) {
  let messageQueue = Promise.resolve();
  async function processMessage(request: WorkerRequest): Promise<void> {
    if (crash !== undefined) {
      postResponse(self, request.id, { id: request.id, ok: false, error: crash }, []);
      return;
    }
    let response: WorkerResponse;
    let transfer: Transferable[] = [];
    try {
      const [value, buffers] = await handle(request);
      response = { id: request.id, ok: true, value };
      transfer = buffers;
    } catch (error) {
      if (trapped(error)) return;
      const failure = failureOf(error);
      response = {
        id: request.id,
        ok: false,
        error: errorMessage(error),
        ...(failure === undefined ? {} : { failure }),
      };
    }
    postResponse(self, request.id, response, transfer);
  }
  self.onmessage = ({ data: request }: MessageEvent<WorkerRequest>) => {
    messageQueue = crash === undefined ? messageQueue.then(() => processMessage(request)) : processMessage(request);
  };
}
