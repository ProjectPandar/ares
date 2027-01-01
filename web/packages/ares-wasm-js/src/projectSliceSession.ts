import type { RequestBody } from "./protocol.js";
import type { SliceResult } from "./toolpaths.js";
import type { DirectProjectSliceOptions } from "./types.js";

/** The Worker request channel, as PlaterSession takes it: the internal WorkerClient is not part of the package. */
type Call = <T>(body: RequestBody, onStatus?: undefined, signal?: AbortSignal) => Promise<T>;

export interface ProjectSessionSliceResult {
  output: SliceResult;
  pluginRevision: string | null;
  pristineExport: "built" | "reused";
}

/** A resident direct-project slice opened by AresSlicer. */
export class ProjectSliceSession {
  readonly #call: Call;
  readonly #sessionId: number;

  /** @internal */
  constructor(call: Call, sessionId: number) {
    this.#call = call;
    this.#sessionId = sessionId;
  }

  /** Admits a replacement or detaches the guest when passed null. */
  replaceGCodePlugin(
    plugin: NonNullable<DirectProjectSliceOptions["gcodePlugin"]> | null,
  ): Promise<{ pluginRevision: string | null }> {
    return this.#call({
      kind: "projectSessionReplace",
      sessionId: this.#sessionId,
      plugin: plugin && { wasm: plugin.wasm.slice(), declarationJson: plugin.declarationJson },
    });
  }

  /** Slices with the attachment current when this request starts in the Worker. */
  slice(
    overrides: Record<string, string | string[]> = {},
    options?: { signal?: AbortSignal },
  ): Promise<ProjectSessionSliceResult> {
    return this.#call(
      {
        kind: "projectSessionSlice",
        sessionId: this.#sessionId,
        overrides: JSON.stringify(overrides),
      },
      undefined,
      options?.signal,
    );
  }

  close(): Promise<void> {
    return this.#call({ kind: "projectSessionClose", sessionId: this.#sessionId });
  }
}
