import { AresSlicer, type AmsSyncRequest } from "../../packages/ares-wasm-js/src/index";
import wasmUrl from "../../packages/ares-wasm-js/src/wasm/ares_wasm_bg.wasm?url";

const worker = new Worker(new URL("../../packages/ares-wasm-js/src/worker.ts", import.meta.url), { type: "module" });
const slicer = new AresSlicer({ worker, wasmUrl });

export async function syncAms(input: { catalog: { vendors: object[] }; request: AmsSyncRequest }) {
  const catalog = await slicer.createPresetCatalog();
  try {
    for (const vendor of input.catalog.vendors) {
      await catalog.addVendor(new TextEncoder().encode(JSON.stringify(vendor)));
    }
    return await catalog.syncAmsList(input.request);
  } finally {
    await catalog.free();
  }
}

Object.assign(window, { syncAms });
