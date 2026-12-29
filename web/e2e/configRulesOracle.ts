// The expected dialog texts and field states of settingsRules.spec.ts come from the real wasm
// core (`configRules`), not copied strings.
import { readFileSync } from "node:fs";
import { fileURLToPath, pathToFileURL } from "node:url";
import type { ConfigRulesRequest, ConfigRulesResult } from "@ares-slicer/wasm";

let loaded: Promise<{ configRules: (request: string) => string }> | null = null;

async function core() {
  if (!loaded) {
    const glue = fileURLToPath(new URL("../packages/ares-wasm-js/src/wasm/ares_wasm.js", import.meta.url));
    const wasm = fileURLToPath(new URL("../packages/ares-wasm-js/src/wasm/ares_wasm_bg.wasm", import.meta.url));
    loaded = import(pathToFileURL(glue).href).then(
      async (mod: {
        default: (options: { module_or_path: Uint8Array }) => Promise<unknown>;
        configRules: (request: string) => string;
      }) => {
        await mod.default({ module_or_path: readFileSync(wasm) });
        return mod;
      },
    );
  }
  return loaded;
}

export async function coreConfigRules(request: ConfigRulesRequest): Promise<ConfigRulesResult> {
  return JSON.parse((await core()).configRules(JSON.stringify(request))) as ConfigRulesResult;
}
