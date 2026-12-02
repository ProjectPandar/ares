import type { SliceResult } from "./toolpaths.js";
import type { DirectProjectSliceOptions } from "./types.js";
import type { WorkerClient } from "./workerClient.js";

export interface ProjectSessionSliceResult {
  output: SliceResult;
  pluginRevision: string | null;
  pristineExport: "built" | "reused";
}

/** A resident direct-project slice opened by AresSlicer. */
export class ProjectSliceSession {
  readonly #client: WorkerClient;
  readonly #sessionId: number;

  constructor(client: WorkerClient, sessionId: number) {
    this.#client = client;
    this.#sessionId = sessionId;
  }

  /** Admits a replacement or detaches the guest when passed null. */
  replaceGCodePlugin(
    plugin: NonNullable<DirectProjectSliceOptions["gcodePlugin"]> | null,
  ): Promise<{ pluginRevision: string | null }> {
    return this.#client.call({
      kind: "projectSessionReplace",
      sessionId: this.#sessionId,
      plugin: plugin && { wasm: plugin.wasm.slice(), declarationJson: plugin.declarationJson },
    });
  }

  /** Slices with the attachment current when this request starts in the Worker. */
  slice(overrides: Record<string, string | string[]> = {}): Promise<ProjectSessionSliceResult> {
    return this.#client.call({
      kind: "projectSessionSlice",
      sessionId: this.#sessionId,
      overrides: JSON.stringify(overrides),
    });
  }

  close(): Promise<void> {
    return this.#client.call({ kind: "projectSessionClose", sessionId: this.#sessionId });
  }
}
