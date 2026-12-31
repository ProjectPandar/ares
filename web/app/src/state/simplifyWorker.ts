/// <reference lib="webworker" />
// Separate short-lived Simplify worker with its own WASM instance. The main thread compiles the
// module once and posts it; the worker only runs the collapse and transfers the result back.
import init, { simplifyMesh } from "@ares-slicer/wasm/simplify";

export type SimplifyWorkerRequest = {
  kind: "simplify";
  module: WebAssembly.Module;
  vertices: Float32Array;
  indices: Uint32Array;
  count: number;
  maxError: number;
};

export type SimplifyWorkerResponse =
  | { kind: "progress"; percent: number }
  | { kind: "done"; vertices: Float32Array; indices: Uint32Array; maxError: number }
  | { kind: "error"; message: string };

const scope = self as unknown as DedicatedWorkerGlobalScope;
let initialized: WebAssembly.Module | null = null;

scope.onmessage = async (event: MessageEvent<SimplifyWorkerRequest>) => {
  const request = event.data;
  try {
    if (initialized !== request.module) {
      await init({ module_or_path: request.module });
      initialized = request.module;
    }
    const result = simplifyMesh(request.vertices, request.indices, request.count, request.maxError, (percent: number) =>
      scope.postMessage({ kind: "progress", percent } satisfies SimplifyWorkerResponse),
    );
    const vertices = result.takeVertices() as Float32Array;
    const indices = result.takeIndices() as Uint32Array;
    const maxError = result.maxError();
    result.free();
    const reply: SimplifyWorkerResponse = { kind: "done", vertices, indices, maxError };
    scope.postMessage(reply, [vertices.buffer, indices.buffer]);
  } catch (error) {
    scope.postMessage({
      kind: "error",
      message: error instanceof Error ? error.message : String(error),
    } satisfies SimplifyWorkerResponse);
  }
};
