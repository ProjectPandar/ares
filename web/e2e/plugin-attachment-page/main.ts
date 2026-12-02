import { AresSlicer } from "@ares-slicer/wasm";
import AresWorker from "@ares-slicer/wasm/worker?worker";
import wasmUrl from "@ares-slicer/wasm/ares_wasm_bg.wasm?url";

const slicer = new AresSlicer({ worker: new AresWorker(), wasmUrl });

async function slice(
  project: number[],
  overrides: Record<string, string | string[]>,
  plugin?: { wasm: number[]; declarationJson: string },
) {
  const options = {
    catalogJson: '{"vendors":[],"imports":[]}',
    gcodePlugin: plugin && { ...plugin, wasm: new Uint8Array(plugin.wasm) },
  };
  const output = await slicer.sliceProject(new Uint8Array(project), 1, overrides, options);
  return Array.from(output.gcode);
}

Object.assign(window, { sliceWithGuest: slice });
await slicer.ready();
document.querySelector("output")!.textContent = "ready";
