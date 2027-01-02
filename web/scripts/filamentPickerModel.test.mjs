import { describe, expect, test } from "bun:test";
import {
  entryDisplayName,
  entryPreview,
  initialPickerSelection,
  isOfficialFilamentPreset,
  officialEntries,
  slotFilamentColor,
  slotPreview,
  storageColours,
} from "../app/src/sidebar/filamentPickerModel.ts";

const entries = [
  {
    code: "10101",
    filamentType: "PLA Basic",
    colorType: "single",
    colors: ["#000000ff"],
    names: { en: "Black", zh: "黑色" },
  },
  {
    code: "10100",
    filamentType: "PLA Basic",
    colorType: "single",
    colors: ["#ffffffff"],
    names: { en: "Jade White" },
  },
  {
    code: "10900",
    filamentType: "PLA Basic",
    colorType: "gradient",
    colors: ["#ffffffff", "#9cdbd9ff"],
    names: { en: "Arctic Whisper", zh: "" },
  },
  {
    code: "99999",
    filamentType: "PLA Basic",
    colorType: "single",
    colors: ["#123456ff"],
    names: {},
  },
];
const table = {
  ids: { GFA00: entries, GFB02: [entries[1]], "": [] },
  translate: { OFblue: "GFB02", OFempty: "GFNOPE" },
  fallback: "GFA00",
};

describe("FilamentPickerDialog opening rule", () => {
  test("matches Bambu presets only", () => {
    expect(isOfficialFilamentPreset("Bambu PLA Basic @BBL X1C")).toBe(true);
    expect(isOfficialFilamentPreset("Bambu ABS")).toBe(true);
    expect(isOfficialFilamentPreset("Generic PLA")).toBe(false);
  });

  test("resolves direct, translated, missing and GFA00 fallback entries", () => {
    expect(officialEntries(table, "GFA00", true)).toBe(entries);
    expect(officialEntries(table, "OFblue", true)).toEqual([entries[1]]);
    expect(officialEntries(table, "OFmissing", true)).toBeUndefined();
    expect(officialEntries(table, "", true)).toBeUndefined();
    expect(officialEntries(table, "", false)).toBe(entries);
    expect(officialEntries(null, "GFA00", true)).toBeUndefined();
    expect(officialEntries({ ...table, ids: {} }, "", false)).toBeUndefined();
  });
});

describe("FilamentPickerDialog labels and initial colour", () => {
  test("uses the app language, then English, then Unknown", () => {
    expect(entryDisplayName(entries[0], "en")).toBe("Black");
    expect(entryDisplayName(entries[0], "zh")).toBe("黑色");
    expect(entryDisplayName(entries[0], "de")).toBe("Black");
    expect(entryDisplayName(entries[3], "en")).toBe("Unknown");
  });

  test("writes upper-case GetAsString form, dropping only FF alpha", () => {
    expect(storageColours(["#ff6a13ff", "#33669980", "#abcdef"])).toEqual(["#FF6A13", "#33669980", "#ABCDEF"]);
  });

  test("sorts the slot colours as the original set does and sets EndSet type", () => {
    expect(slotFilamentColor({ primary: "#0000FF", colours: ["#0000FF", "#FF0000"], gradient: false })).toEqual({
      colors: ["#ff0000ff", "#0000ffff"],
      colorType: "multi",
    });
    expect(slotFilamentColor({ primary: "#ffffff", colours: ["#ffffff", "#000000"], gradient: true })).toEqual({
      colors: ["#000000ff", "#ffffffff"],
      colorType: "gradient",
    });
    expect(slotFilamentColor({ primary: "#FF0000", colours: ["#FF0000", "#FF0000"], gradient: true })).toEqual({
      colors: ["#ff0000ff"],
      colorType: "single",
    });
    expect(slotFilamentColor({ primary: "#FF0000", colours: [], gradient: false })).toEqual({
      colors: [],
      colorType: "single",
    });
  });

  test("finds the initial grid entry by the current colour key and localized name", () => {
    const white = slotFilamentColor({ primary: "#FFFFFF", colours: ["#FFFFFF"], gradient: false });
    expect(initialPickerSelection(entries, white)).toEqual({ selectedIndex: 1, matchedName: "Jade White" });
    const gradient = slotFilamentColor({
      primary: "#FFFFFF",
      colours: ["#FFFFFF", "#9CDBD9"],
      gradient: true,
    });
    expect(initialPickerSelection(entries, gradient)).toEqual({ selectedIndex: 2, matchedName: "Arctic Whisper" });
    const cyan = slotFilamentColor({ primary: "#0086D6", colours: ["#0086D6"], gradient: false });
    expect(initialPickerSelection(entries, cyan)).toEqual({ selectedIndex: -1, matchedName: "" });
  });

  test("builds preview labels for official and unmatched slot colours", () => {
    expect(entryPreview(entries[2])).toEqual({
      name: "Arctic Whisper",
      code: "10900",
      colors: ["#ffffffff", "#9cdbd9ff"],
      gradient: true,
    });
    expect(
      slotPreview(
        { primary: "#abcdef", colours: ["#ABCDEF"], gradient: false },
        slotFilamentColor({ primary: "#abcdef", colours: ["#ABCDEF"], gradient: false }),
      ),
    ).toMatchObject({
      name: "#ABCDEF",
      code: "",
      gradient: false,
    });
    expect(
      slotPreview(
        { primary: "", colours: [], gradient: false },
        slotFilamentColor({ primary: "", colours: [], gradient: false }),
      ).name,
    ).toBe("Null Color");
    expect(
      slotPreview(
        { primary: "#123456", colours: ["#123456", "#654321"], gradient: false },
        slotFilamentColor({ primary: "#123456", colours: ["#123456", "#654321"], gradient: false }),
      ).name,
    ).toBe("Multiple Color");
  });
});
