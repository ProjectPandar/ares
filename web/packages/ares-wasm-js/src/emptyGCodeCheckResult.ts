import type { GCodeCheckResult } from "./toolpaths.js";

/** No printable-area or height conflict (`GCodeProcessorResult::gcode_check_result`). */
export function emptyGCodeCheckResult(): GCodeCheckResult {
  return {
    errorCode: 0,
    printAreaErrorInfos: {},
    printHeightErrorInfos: {},
    toolpathOutside: false,
    toolHeightOutside: false,
    filamentPrintableConflict: [],
  };
}
