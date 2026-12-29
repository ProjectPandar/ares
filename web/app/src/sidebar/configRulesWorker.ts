// Pure rules evaluation in a second small worker, so edits do not wait for a running slice.
import init, { configRules, decodeConfigValuesJson } from "@ares-slicer/wasm/configRulesWasm";

type Incoming =
  | { kind: "init"; module: WebAssembly.Module }
  | { kind: "evaluate"; id: number; request: string }
  | { kind: "decode"; id: number; entries: [string, string][] };

const scope = self as unknown as {
  onmessage: ((event: MessageEvent<Incoming>) => void) | null;
  postMessage(message: unknown): void;
};

let ready: Promise<void> | null = null;

scope.onmessage = (event) => {
  const message = event.data;
  if (message.kind === "init") {
    ready = init({ module_or_path: message.module }).then(() => undefined);
    void ready.then(
      () => scope.postMessage({ id: 0, ok: true }),
      (error: unknown) => scope.postMessage({ id: 0, ok: false, error: String(error) }),
    );
    return;
  }
  void (async () => {
    try {
      if (!ready) throw new Error("rules worker is not initialised");
      await ready;
      const result =
        message.kind === "evaluate"
          ? JSON.parse(configRules(message.request))
          : JSON.parse(decodeConfigValuesJson(JSON.stringify(message.entries)));
      scope.postMessage({ id: message.id, ok: true, result });
    } catch (error) {
      const fatal = error instanceof Error && error.name === "RuntimeError";
      scope.postMessage({
        id: message.id,
        ok: false,
        error: error instanceof Error ? error.message : String(error),
        ...(fatal ? { fatal: true } : {}),
      });
    }
  })();
};
