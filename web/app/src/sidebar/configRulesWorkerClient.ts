// Persistent second worker sharing the compiled rules module with the main thread.
import type { ConfigRulesRequest, ConfigRulesResult, ConfigValue } from "@ares-slicer/wasm";
import wasmUrl from "@ares-slicer/wasm/ares_wasm_bg.wasm?url";

type Reply = { id: number; ok: true; result: unknown } | { id: number; ok: false; error: string };

class RulesWorkerClient {
  #worker = new Worker(new URL("./configRulesWorker.ts", import.meta.url), { type: "module" });
  #nextId = 1;
  #pending = new Map<number, { resolve: (value: unknown) => void; reject: (error: Error) => void }>();
  #ready: Promise<void>;

  constructor() {
    this.#ready = new Promise<void>((resolve, reject) => {
      this.#pending.set(0, {
        resolve: () => resolve(),
        reject: (error) => reject(error),
      });
      void fetchWasm()
        .then((bytes) => WebAssembly.compile(bytes))
        .then(
          (module) => this.#worker.postMessage({ kind: "init", module }),
          (error: unknown) => reject(error instanceof Error ? error : new Error(String(error))),
        );
    });
    this.#worker.onmessage = (event: MessageEvent<Reply>) => {
      const reply = event.data;
      const waiter = this.#pending.get(reply.id);
      if (!waiter) return;
      this.#pending.delete(reply.id);
      if (reply.ok) waiter.resolve(reply.result);
      else waiter.reject(new Error(reply.error));
    };
    this.#worker.onerror = (event) => {
      const error = new Error(event.message || "rules worker failed");
      for (const waiter of this.#pending.values()) waiter.reject(error);
      this.#pending.clear();
      this.#worker.terminate();
    };
  }

  async call<T>(message: Record<string, unknown>): Promise<T> {
    await this.#ready;
    const id = this.#nextId++;
    return new Promise<T>((resolve, reject) => {
      this.#pending.set(id, { resolve: (value) => resolve(value as T), reject });
      this.#worker.postMessage({ ...message, id });
    });
  }
}

async function fetchWasm(): Promise<ArrayBuffer> {
  const response = await fetch(wasmUrl);
  if (!response.ok) throw new Error(`cannot load the rules module: ${response.status}`);
  return response.arrayBuffer();
}

let client: RulesWorkerClient | null = null;
function rulesWorker(): RulesWorkerClient {
  client ??= new RulesWorkerClient();
  return client;
}

export function evaluateRulesInWorker(request: ConfigRulesRequest): Promise<ConfigRulesResult> {
  return rulesWorker().call<ConfigRulesResult>({ kind: "evaluate", request: JSON.stringify(request) });
}

export function decodeRuleValues(entries: [string, string][]): Promise<ConfigValue[]> {
  return rulesWorker().call<ConfigValue[]>({ kind: "decode", entries });
}
