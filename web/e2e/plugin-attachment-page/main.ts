import { AresSlicer } from "@ares-slicer/wasm";
import AresWorker from "@ares-slicer/wasm/worker?worker";
import wasmUrl from "@ares-slicer/wasm/ares_wasm_bg.wasm?url";

const slicer = new AresSlicer({ worker: new AresWorker(), wasmUrl });

async function slice(
  project: number[],
  overrides: Record<string, string | string[]>,
  plugin?: { wasm: number[]; declarationJson: string },
  withCatalog = true,
  repeat = 1,
) {
  const options = {
    catalogJson: withCatalog ? '{"vendors":[],"imports":[]}' : undefined,
    gcodePlugin: plugin && { ...plugin, wasm: new Uint8Array(plugin.wasm) },
  };
  const results = [];
  for (let i = 0; i < repeat; i++) {
    const output = await slicer.sliceProject(new Uint8Array(project), 1, overrides, options);
    results.push(Array.from(output.gcode));
  }
  return results;
}

Object.assign(window, { sliceWithGuest: slice });
await slicer.ready();
document.querySelector("output")!.textContent = "ready";
