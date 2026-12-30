import { slice_stl } from "./wasm/ares_wasm.js";
import { emptyGCodeCheckResult, type SliceResult } from "./toolpaths.js";
import { owned, replaceViewer } from "./workerViewer.js";

/** `sliceStl` response: the direct G-code without recorded moves, with an empty check result. */
export async function sliceStlResult(input: Uint8Array, options: string): Promise<[SliceResult, Transferable[]]> {
  replaceViewer();
  const result: SliceResult = {
    gcode: owned(await slice_stl(input, options)),
    filename: "",
    slicedFilename: "",
    toolpaths: null,
    gcodeCheckResult: emptyGCodeCheckResult(),
    warnings: [],
  };
  return [result, [result.gcode.buffer]];
}
