import { describe, expect, test } from "bun:test";
import { clearFilamentSlotName, replaceFilamentSlotName } from "../app/src/state/filamentPresetSlots.ts";

describe("Sidebar::update_presets_from_to for filament preset names", () => {
  test("Save As replaces every slot that used the old preset name", () => {
    expect(replaceFilamentSlotName(["A", "B", "A", "C"], "A", "A2")).toEqual(["A2", "B", "A2", "C"]);
    expect(replaceFilamentSlotName(["B", "C"], "A", "A2")).toEqual(["B", "C"]);
  });

  test("Delete clears every slot that used the deleted preset name", () => {
    expect(clearFilamentSlotName(["A", "B", "A"], "A")).toEqual(["", "B", ""]);
    expect(clearFilamentSlotName(["B"], "A")).toEqual(["B"]);
  });
});
