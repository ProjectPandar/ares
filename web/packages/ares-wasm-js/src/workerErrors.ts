import type { WorkerResponse } from "./protocol.js";
import type { SliceFailure } from "./toolpaths.js";

/** The visible message of an error without a nested `Error:` prefix. */
export function errorMessage(error: unknown): string {
  if (error instanceof Error) return error.message;
  if (typeof error === "string") return error;
  return String(error);
}

/** The structured slice failure carried by a wasm rejection, if any. */
export function failureOf(error: unknown): SliceFailure | undefined {
  if (!(error instanceof Error) || !("failure" in error)) return undefined;
  const raw = (error as Error & { failure?: unknown }).failure;
  if (typeof raw !== "string") return undefined;
  try {
    return JSON.parse(raw) as SliceFailure;
  } catch {
    return undefined;
  }
}

/**
 * Posts a response with optional transferables, falling back to a plain error reply if cloning or
 * transferring throws so the serialized message queue never rejects permanently.
 */
export function postResponse(
  target: { postMessage(message: WorkerResponse, transfer?: Transferable[]): void },
  id: number,
  response: WorkerResponse,
  transfer: Transferable[],
): void {
  try {
    target.postMessage(response, transfer);
  } catch (error) {
    try {
      target.postMessage({ id, ok: false, error: errorMessage(error) });
    } catch {
      // Secondary postMessage failure: keep the message queue alive for subsequent requests.
    }
  }
}

declare const self: DedicatedWorkerGlobalScope;

/** Posts each slicing status of request `id` to the client before the request's response. */
export function reportStatus(id: number) {
  return (percent: number, text: string) =>
    self.postMessage({ id, status: { percent, text } } satisfies WorkerResponse);
}
