import { describe, expect, test } from "bun:test";
import { sliceEngines } from "../app/src/state/sliceEngines.ts";

const base = { cores: 8, memoryGb: undefined, touch: false };

describe("sliceEngines", () => {
  test("never exceeds the plates to slice and keeps one engine for a single plate", () => {
    expect(sliceEngines(1, base)).toBe(1);
    expect(sliceEngines(2, base)).toBe(2);
    expect(sliceEngines(3, base)).toBe(3);
    expect(sliceEngines(6, base)).toBe(4);
  });

  test("uses half the cores, capped at four", () => {
    expect(sliceEngines(6, { ...base, cores: 1 })).toBe(1);
    expect(sliceEngines(6, { ...base, cores: 2 })).toBe(1);
    expect(sliceEngines(6, { ...base, cores: 3 })).toBe(1);
    expect(sliceEngines(6, { ...base, cores: 4 })).toBe(2);
    expect(sliceEngines(6, { ...base, cores: 6 })).toBe(3);
    expect(sliceEngines(6, { ...base, cores: 8 })).toBe(4);
    expect(sliceEngines(6, { ...base, cores: 12 })).toBe(4);
    expect(sliceEngines(6, { ...base, cores: 32 })).toBe(4);
  });

  test("uses one engine on touch devices", () => {
    expect(sliceEngines(6, { ...base, cores: 16, touch: true })).toBe(1);
  });

  test("limits engines by deviceMemory: 4 GB or less one, below 8 GB two, undefined or 8 GB no limit", () => {
    expect(sliceEngines(6, { ...base, memoryGb: 0.5 })).toBe(1);
    expect(sliceEngines(6, { ...base, memoryGb: 2 })).toBe(1);
    expect(sliceEngines(6, { ...base, memoryGb: 4 })).toBe(1);
    expect(sliceEngines(6, { ...base, memoryGb: 6 })).toBe(2);
    expect(sliceEngines(6, { ...base, memoryGb: 7.5 })).toBe(2);
    expect(sliceEngines(6, { ...base, memoryGb: 8 })).toBe(4);
    expect(sliceEngines(6, { ...base, memoryGb: undefined })).toBe(4);
  });

  test("memory limit also applies to slower core counts", () => {
    expect(sliceEngines(6, { cores: 4, memoryGb: 6, touch: false })).toBe(2);
    expect(sliceEngines(6, { cores: 4, memoryGb: 4, touch: false })).toBe(1);
  });
});
