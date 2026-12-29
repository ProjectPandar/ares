import { describe, expect, test } from "bun:test";
import {
  suppressTemperatureWarning,
  temperatureWarningSuppressed,
} from "../app/src/state/temperatureWarnings.ts";

describe("filament temperature warning dismissal", () => {
  test("remembers only the chosen preset for the page session", () => {
    expect(temperatureWarningSuppressed("Preset A")).toBe(false);
    suppressTemperatureWarning("Preset A");
    expect(temperatureWarningSuppressed("Preset A")).toBe(true);
    expect(temperatureWarningSuppressed("Preset B")).toBe(false);
  });
});
