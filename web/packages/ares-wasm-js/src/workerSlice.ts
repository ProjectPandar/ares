import { slice_stl } from "./wasm/ares_wasm.js";
import type { SliceResult } from "./toolpaths.js";
import { owned } from "./workerViewer.js";

/** STL slicing result with the zeroed G-code check payload (`sliceStl`). */
export async function sliceStlResult(
  input: Uint8Array,
  options: Parameters<typeof slice_stl>[1],
): Promise<[SliceResult, Transferable[]]> {
  const result: SliceResult = {
    gcode: owned(await slice_stl(input, options)),
    filename: "",
    slicedFilename: "",
    toolpaths: null,
    gcodeCheckResult: {
      errorCode: 0,
      printAreaErrorInfos: {},
      printHeightErrorInfos: {},
      toolpathOutside: false,
      toolHeightOutside: false,
      filamentPrintableConflict: [],
    },
    warnings: [],
  };
  return [result, [result.gcode.buffer]];
}
