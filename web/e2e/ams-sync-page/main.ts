import { AresSlicer, type AmsSyncProject, type AmsSyncRequest } from "../../packages/ares-wasm-js/src/index";
import wasmUrl from "../../packages/ares-wasm-js/src/wasm/ares_wasm_bg.wasm?url";

const worker = new Worker(new URL("../../packages/ares-wasm-js/src/worker.ts", import.meta.url), { type: "module" });
const slicer = new AresSlicer({ worker, wasmUrl });

async function withCatalog<T>(input: {
  catalog: { vendors: object[] };
  run: (catalog: Awaited<ReturnType<typeof slicer.createPresetCatalog>>) => Promise<T>;
}) {
  const catalog = await slicer.createPresetCatalog();
  try {
    for (const vendor of input.catalog.vendors) {
      await catalog.addVendor(new TextEncoder().encode(JSON.stringify(vendor)));
    }
    return await input.run(catalog);
  } finally {
    await catalog.free();
  }
}

export async function syncAms(input: { catalog: { vendors: object[] }; request: AmsSyncRequest }) {
  return withCatalog({ catalog: input.catalog, run: (catalog) => catalog.syncAmsList(input.request) });
}

export async function syncHubAms(input: { catalog: { vendors: object[] }; printer: unknown; project: AmsSyncProject }) {
  return withCatalog({
    catalog: input.catalog,
    run: (catalog) => catalog.syncHubAmsList(JSON.stringify(input.printer), input.project),
  });
}

Object.assign(window, { syncAms, syncHubAms });
