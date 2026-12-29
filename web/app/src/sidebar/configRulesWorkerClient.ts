// Persistent second worker sharing the compiled rules module with the main thread.
import type { ConfigRulesRequest, ConfigRulesResult, ConfigValue } from "@ares-slicer/wasm";
import wasmUrl from "@ares-slicer/wasm/ares_wasm_bg.wasm?url";

type Reply = { id: number; ok: true; result: unknown } | { id: number; ok: false; error: string; fatal?: boolean };

let client: RulesWorkerClient | null = null;

class RulesWorkerClient {
  #worker: Worker | null = null;
  #nextId = 1;
  #pending = new Map<number, { resolve: (value: unknown) => void; reject: (error: Error) => void }>();
  #ready: Promise<void>;
  #dead = false;

  constructor() {
    this.#ready = new Promise<void>((resolve, reject) => {
      this.#pending.set(0, { resolve: () => resolve(), reject: (error) => reject(error) });
    });
    const worker = new Worker(new URL("./configRulesWorker.ts", import.meta.url), { type: "module" });
    this.#worker = worker;
    worker.onmessage = (event: MessageEvent<Reply>) => {
      const reply = event.data;
      const waiter = this.#pending.get(reply.id);
      if (!waiter) return;
      this.#pending.delete(reply.id);
      if (reply.ok) {
        waiter.resolve(reply.result);
        return;
      }
      const error = new Error(reply.error);
      waiter.reject(error);
      if (reply.fatal || reply.id === 0) this.#fail(error);
    };
    worker.onerror = (event) => {
      this.#fail(new Error(event.message || "rules worker failed"));
    };
    void fetchWasm()
      .then((bytes) => WebAssembly.compile(bytes))
      .then(
        (module) => {
          if (!this.#dead) worker.postMessage({ kind: "init", module });
        },
        (error: unknown) => this.#fail(error instanceof Error ? error : new Error(String(error))),
      );
  }

  #fail(error: Error) {
    if (this.#dead) return;
    this.#dead = true;
    const pending = [...this.#pending.values()];
    this.#pending.clear();
    for (const waiter of pending) waiter.reject(error);
    const worker = this.#worker;
    this.#worker = null;
    worker?.terminate();
    if (client === this) client = null;
  }

  async call<T>(message: Record<string, unknown>): Promise<T> {
    await this.#ready;
    if (this.#dead || !this.#worker) throw new Error("rules worker is not running");
    const id = this.#nextId++;
    const worker = this.#worker;
    return new Promise<T>((resolve, reject) => {
      this.#pending.set(id, { resolve: (value) => resolve(value as T), reject });
      try {
        worker.postMessage({ ...message, id });
      } catch (error) {
        this.#pending.delete(id);
        const failure = error instanceof Error ? error : new Error(String(error));
        reject(failure);
        this.#fail(failure);
      }
    });
  }
}

async function fetchWasm(): Promise<ArrayBuffer> {
  const response = await fetch(wasmUrl);
  if (!response.ok) throw new Error(`cannot load the rules module: ${response.status}`);
  return response.arrayBuffer();
}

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
