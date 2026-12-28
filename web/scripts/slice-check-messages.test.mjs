import { expect, test } from "bun:test";
import { sliceCheckMessages } from "../app/src/state/sliceCheck.ts";

const result = (overrides) => ({
  errorCode: 0,
  printAreaErrorInfos: {},
  printHeightErrorInfos: {},
  toolpathOutside: false,
  toolHeightOutside: false,
  filamentPrintableConflict: [],
  ...overrides,
});

test("Bambu H2D errors name the nozzles and use the original plural rules", () => {
  const check = result({
    errorCode: 3,
    printAreaErrorInfos: {
      0: [
        [0, 1],
        [0, 2],
      ],
    },
    printHeightErrorInfos: {
      1: [
        [0, 3],
        [0, 4],
      ],
    },
  });
  expect(sliceCheckMessages(check, true)).toEqual([
    "Filaments 1, 1 are placed in the left nozzle, but the generated G-code path exceeds the printable range of the left nozzle.",
    "Filament 1 is placed in the right nozzle, but the generated G-code path exceeds the printable height of the right nozzle.",
    "Open wiki for more information.",
  ]);
});

test("other printers keep Tool N for area errors and always use nozzle names for height errors", () => {
  const check = result({
    errorCode: 3,
    printAreaErrorInfos: { 1: [[0, 1]] },
    printHeightErrorInfos: {
      0: [
        [0, 1],
        [1, 2],
      ],
    },
  });
  expect(sliceCheckMessages(check, false)).toEqual([
    "Filament 1 is placed in the Tool 2, but the generated G-code path exceeds the printable range of the Tool 2.",
    "Filaments 1, 2 are placed in the left nozzle, but the generated G-code path exceeds the printable height of the left nozzle.",
    "Open wiki for more information.",
  ]);
});
