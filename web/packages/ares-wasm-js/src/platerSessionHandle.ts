import type { PlaterEdit, RequestBody } from "./protocol.js";
import type { PlaterLayout, SlicingStatus } from "./types.js";

type PlaterSessionCall = (body: RequestBody, onStatus?: (status: SlicingStatus) => void) => Promise<unknown>;

/** The plater instance query kinds the session handle can issue (`workerClient.ts` transport). */
export type InstanceQuery =
  "platerLayOnFacePlanes" | "platerBoundingSphere" | "platerAbsoluteRotation" | "platerScaleAndSize";

export class PlaterSessionHandle {
  readonly #call: PlaterSessionCall;
  readonly #sessionId: number;
  #nextSnapshotId = 0;

  /** @internal */
  constructor(call: PlaterSessionCall, sessionId: number) {
    this.#call = call;
    this.#sessionId = sessionId;
  }

  protected get sessionId(): number {
    return this.#sessionId;
  }

  protected request(body: RequestBody, onStatus?: (status: SlicingStatus) => void): Promise<unknown> {
    return this.#call(body, onStatus);
  }

  protected instanceQuery<T>(kind: InstanceQuery, object: number, instance: number): Promise<T> {
    return this.request({ kind, sessionId: this.sessionId, object, instance }) as Promise<T>;
  }

  protected async edit(edit: PlaterEdit): Promise<PlaterLayout> {
    return (await this.request({ kind: "platerEdit", sessionId: this.sessionId, edit })) as PlaterLayout;
  }

  /** Takes a snapshot of the worker's current model and plates and returns its id. */
  takeSnapshot(): number {
    const snapshotId = this.#nextSnapshotId++;
    void this.#call({ kind: "platerTakeSnapshot", sessionId: this.#sessionId, snapshotId });
    return snapshotId;
  }

  /** Puts back a snapshot (`UndoRedo::StackImpl::load_snapshot`); every slice result is dropped as by an edit. */
  async loadSnapshot(snapshotId: number): Promise<PlaterLayout> {
    return (await this.#call({ kind: "platerLoadSnapshot", sessionId: this.#sessionId, snapshotId })) as PlaterLayout;
  }

  /** Releases snapshots no longer needed. */
  async dropSnapshots(snapshotIds: number[]): Promise<void> {
    await this.#call({ kind: "platerDropSnapshots", sessionId: this.#sessionId, snapshotIds });
  }

  /** Releases the worker's session. */
  async free(): Promise<void> {
    await this.#call({ kind: "platerFree", sessionId: this.#sessionId });
  }
}
