import { expect, test } from "bun:test";
import { sliceCheckNotices } from "../app/src/state/sliceCheck.ts";

const result = (overrides) => ({
  errorCode: 0,
  printAreaErrorInfos: {},
  printHeightErrorInfos: {},
  toolpathOutside: false,
  toolHeightOutside: false,
  filamentPrintableConflict: [],
  ...overrides,
});

test("separate native G-code check notices carry Error prefixes and links", () => {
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
    toolHeightOutside: true,
    toolpathOutside: true,
    filamentPrintableConflict: [0],
  });
  expect(sliceCheckNotices(check, true)).toEqual([
    {
      kind: "extruder-range",
      text: "Error:\nFilaments 1, 1 are placed in the left nozzle, but the generated G-code path exceeds the printable range of the left nozzle.",
      link: "regroup",
    },
    {
      kind: "extruder-height",
      text: "Error:\nFilament 1 is placed in the right nozzle, but the generated G-code path exceeds the printable height of the right nozzle.\nOpen wiki for more information.",
    },
    { kind: "tool-height", text: "Error:\nA G-code path goes beyond the max print height." },
    { kind: "toolpath-outside", text: "Error:\nA G-code path goes beyond plate boundaries." },
    {
      kind: "bed-filament",
      text: "Error:\nFilament 1  cannot be printed directly on the surface of this plate.",
      link: "wiki",
    },
  ]);
  expect(sliceCheckNotices(result({ errorCode: 1, printAreaErrorInfos: { 1: [[0, 1]] } }), false)).toEqual([
    {
      kind: "extruder-range",
      text: "Error:\nFilament 1 is placed in the Tool 2, but the generated G-code path exceeds the printable range of the Tool 2.",
    },
  ]);
});
