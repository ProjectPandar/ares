import type { WorkerRequest } from "./protocol.js";
import { decodeConfigValuesJson, encodeConfigValuesJson } from "./wasm/ares_wasm.js";
import { errorMessage } from "./workerErrors.js";

export function handleConfigValues(
  request: Extract<WorkerRequest, { kind: "decodeConfigValues" | "encodeConfigValues" }>,
): [unknown, Transferable[]] {
  if (request.kind === "decodeConfigValues") {
    try {
      return [JSON.parse(decodeConfigValuesJson(JSON.stringify(request.entries))), []];
    } catch (error) {
      throw new Error(errorMessage(error), { cause: error });
    }
  }
  for (const [key, value] of request.entries) {
    if (value === undefined) throw new Error(`${key} = undefined: expected a config value`);
  }
  try {
    return [JSON.parse(encodeConfigValuesJson(JSON.stringify(request.entries))), []];
  } catch (error) {
    throw new Error(errorMessage(error), { cause: error });
  }
}
