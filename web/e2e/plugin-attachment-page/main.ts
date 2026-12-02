import { AresSlicer } from "@ares-slicer/wasm";
import AresWorker from "@ares-slicer/wasm/worker?worker";
import jsRunnerUrl from "@ares-slicer/wasm/ares-gcode-js-runner.wasm?url";
import wasmUrl from "@ares-slicer/wasm/ares_wasm_bg.wasm?url";

const slicer = new AresSlicer({ worker: new AresWorker(), wasmUrl, jsRunnerUrl });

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

async function sliceWithJsGuest(
  project: number[],
  overrides: Record<string, string | string[]>,
  jsGCodePlugin: { source: string; declarationJson: string },
) {
  const options = { catalogJson: '{"vendors":[],"imports":[]}', jsGCodePlugin };
  const output = await slicer.sliceProject(new Uint8Array(project), 1, overrides, options);
  return Array.from(output.gcode);
}

Object.assign(window, { sliceWithGuest: slice, sliceWithJsGuest });
await slicer.ready();
document.querySelector("output")!.textContent = "ready";
