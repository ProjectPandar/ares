import { describe, expect, test } from "bun:test";
import { decodeGCodeLine, indexGCodeLines } from "../app/src/preview/gcodeLines.ts";

function referenceSplit(gcode) {
  const all = new TextDecoder().decode(gcode).split("\n");
  if (all.at(-1) === "") all.pop();
  return all;
}

/**
 * Failure inventory for byte-offset G-code line indexing:
 * 1. Empty buffer returns `[""]` instead of `[]` (`if (all.at(-1) === "") all.pop()`).
 * 2. Trailing `\n` leaves an extra trailing empty line or drops a preceding blank line (`\n\n`).
 * 3. Missing trailing `\n` drops the final line.
 * 4. CRLF (`\r\n`) strips `\r` differently from `.split("\n")`.
 * 5. Multi-byte UTF-8 comments shift byte offsets vs character indices.
 */
describe("GCodeWindow byte-offset line indexer", () => {
  const samples = [
    "",
    "\n",
    "\n\n",
    "G28",
    "G28\n",
    "G1 X10 Y20 E0.5 ; first\nG1 X20 Y30 E1.0\n",
    "G1 X10\n\n; comment after blank\nM84",
    "G1 X1\r\nG1 X2\r\n",
    "G1 X1\r\nG1 X2\r",
    "; 切片温度 210°C — naïve café 🚀\nG1 X42.125 Y-3.5 F9000 ; 100% 速度\n\nM104 S0\n",
  ];

  test("matches TextDecoder.decode(gcode).split('\\n') with trailing empty pop across edge cases", () => {
    const encoder = new TextEncoder();
    for (const sample of samples) {
      const bytes = encoder.encode(sample);
      const expected = referenceSplit(bytes);
      const ends = indexGCodeLines(bytes);
      expect(ends.length).toBe(expected.length);
      const actual = [];
      for (let i = 0; i < ends.length; i++) {
        actual.push(decodeGCodeLine(bytes, ends, i));
      }
      expect(actual).toEqual(expected);
    }
  });
});
