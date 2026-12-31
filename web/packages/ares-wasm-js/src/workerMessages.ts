import type { SlicingStatus } from "./types.js";
import type { SliceFailure } from "./toolpaths.js";
import type { ObjectTableWorkerRequest } from "./objectTableProtocol.js";
import type { WorkerRequest } from "./protocol.js";

/** Every request kind the worker accepts. */
export type AllWorkerRequest = WorkerRequest | ObjectTableWorkerRequest;

/** A request before the client assigns its `id`. */
export type RequestBody = AllWorkerRequest extends infer R ? (R extends unknown ? Omit<R, "id"> : never) : never;

export type WorkerResponse =
  | { id: number; status: SlicingStatus }
  | { id: number; chunk: Uint8Array<ArrayBuffer> }
  | { id: number; ok: true; value: unknown }
  | { id: number; ok: false; error: string; failure?: SliceFailure }
  // The module trapped: every open and later request fails with this text.
  | { crash: string };
