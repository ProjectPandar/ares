const decoder = new TextDecoder();

/**
 * Indexes `0x0a` (`\n`) end offsets of `gcode` into a `Uint32Array` with the exact
 * line count and boundaries of `new TextDecoder().decode(gcode).split("\n")`
 * followed by `if (all.at(-1) === "") all.pop()`.
 */
export function indexGCodeLines(gcode: Uint8Array): Uint32Array {
  const len = gcode.length;
  let newlines = 0;
  for (let i = 0; i < len; i++) {
    if (gcode[i] === 0x0a) newlines++;
  }
  const trailing = len > 0 && gcode[len - 1] !== 0x0a ? 1 : 0;
  const ends = new Uint32Array(newlines + trailing);
  let line = 0;
  for (let i = 0; i < len; i++) {
    if (gcode[i] === 0x0a) ends[line++] = i;
  }
  if (trailing) ends[line] = len;
  return ends;
}

/** Decodes 0-based `lineIndex` from `gcode` using `ends` from `indexGCodeLines`. */
export function decodeGCodeLine(gcode: Uint8Array, ends: Uint32Array, lineIndex: number): string {
  const start = lineIndex === 0 ? 0 : ends[lineIndex - 1] + 1;
  return decoder.decode(gcode.subarray(start, ends[lineIndex]));
}
