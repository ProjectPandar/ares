import type { CenterOfMassMarkers, PackedCenterOfMassMarkers } from "./centerOfMass.js";
import { wrapCenterOfMassMarkers } from "./centerOfMass.js";
import type { PlaterEdit, RequestBody } from "./protocol.js";
import type { PlaterLayout, SlicingStatus } from "./types.js";

type PlaterSessionCall = (
  body: RequestBody,
  onStatus?: (status: SlicingStatus) => void,
  signal?: AbortSignal,
) => Promise<unknown>;

/** The helper engine client `sliceAll` uses; `WorkerClient` satisfies it without exposing that module in the package types. */
export interface HelperEngineClient {
  call<T>(
    body: RequestBody,
    onStatus?: (status: SlicingStatus) => void,
    onChunk?: (chunk: Uint8Array<ArrayBuffer>) => void,
    options?: { signal?: AbortSignal },
  ): Promise<T>;
  terminate(): void;
}

/** The plater instance query kinds the session handle can issue (`workerClient.ts` transport). */
export type InstanceQuery = "platerLayOnFacePlanes" | "platerBoundingSphere" | "platerAbsoluteRotation";

export class PlaterSessionHandle {
  /** Reads the sidebar's edited global process config at request time. */
  readGlobalProcessOverrides?: () => Promise<Record<string, string | string[]>>;
  readonly #call: PlaterSessionCall;
  readonly #sessionId: number;
  readonly #newHelperClient?: (onCrash?: (message: string) => void) => HelperEngineClient | undefined;
  #nextSnapshotId = 0;

  /** @internal */
  constructor(
    call: PlaterSessionCall,
    sessionId: number,
    readGlobalProcessOverrides?: () => Promise<Record<string, string | string[]>>,
    newHelperClient?: (onCrash?: (message: string) => void) => HelperEngineClient | undefined,
  ) {
    this.#call = call;
    this.#sessionId = sessionId;
    this.readGlobalProcessOverrides = readGlobalProcessOverrides;
    this.#newHelperClient = newHelperClient;
  }

  /** @internal Creates a helper engine client for `sliceAll`. */
  newHelperClient(onCrash?: (message: string) => void): HelperEngineClient | undefined {
    return this.#newHelperClient?.(onCrash);
  }

  protected get sessionId(): number {
    return this.#sessionId;
  }

  protected request(
    body: RequestBody,
    onStatus?: (status: SlicingStatus) => void,
    signal?: AbortSignal,
  ): Promise<unknown> {
    return this.#call(body, onStatus, signal);
  }

  protected instanceQuery<T>(kind: InstanceQuery, object: number, instance: number): Promise<T> {
    return this.request({
      kind,
      sessionId: this.sessionId,
      object,
      instance,
    }) as Promise<T>;
  }

  protected async globalOverrides(): Promise<Record<string, string | string[]> | undefined> {
    return this.readGlobalProcessOverrides?.();
  }

  protected async edit(edit: PlaterEdit): Promise<PlaterLayout> {
    const globalOverrides = await this.globalOverrides();
    return (await this.request({
      kind: "platerEdit",
      sessionId: this.sessionId,
      edit,
      ...(globalOverrides === undefined ? {} : { globalOverrides }),
    })) as PlaterLayout;
  }

  /** Takes a snapshot of the worker's current model and plates and returns its id. */
  takeSnapshot(): number {
    const snapshotId = this.#nextSnapshotId++;
    void this.#call({
      kind: "platerTakeSnapshot",
      sessionId: this.#sessionId,
      snapshotId,
    }).catch(() => undefined);
    return snapshotId;
  }

  /** Puts back a snapshot (`UndoRedo::StackImpl::load_snapshot`); every slice result is dropped as by an edit. */
  async loadSnapshot(snapshotId: number): Promise<PlaterLayout> {
    return (await this.#call({
      kind: "platerLoadSnapshot",
      sessionId: this.#sessionId,
      snapshotId,
    })) as PlaterLayout;
  }

  /** Releases snapshots no longer needed. */
  async dropSnapshots(snapshotIds: number[]): Promise<void> {
    await this.#call({
      kind: "platerDropSnapshots",
      sessionId: this.#sessionId,
      snapshotIds,
    });
  }

  /** Prepare-view center-of-mass markers of the session for the selected filament densities. */
  async centerOfMassMarkers(densities: readonly number[]): Promise<CenterOfMassMarkers> {
    const packed = (await this.request({
      kind: "platerCenterOfMass",
      sessionId: this.#sessionId,
      densities: [...densities],
    })) as PackedCenterOfMassMarkers;
    return wrapCenterOfMassMarkers(packed, (body) => this.#call(body), this.#sessionId);
  }

  /** Releases the worker's session. */
  async free(): Promise<void> {
    await this.#call({ kind: "platerFree", sessionId: this.#sessionId });
  }
}
