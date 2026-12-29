import { beforeEach, describe, expect, test } from "bun:test";

const store = new Map();
globalThis.localStorage = {
  getItem: (key) => store.get(key) ?? null,
  setItem: (key, value) => store.set(key, String(value)),
  removeItem: (key) => store.delete(key),
};

const { initialSaveName, saveParent } = await import("../app/src/sidebar/presetSaveContext.ts");

const info = (extra = {}) => ({
  system: false,
  project_embedded: false,
  default: false,
  inherits: "",
  alias: "",
  from_bundle: false,
  ...extra,
});

describe("Save preset dialog initial state", () => {
  beforeEach(() => store.clear());

  test("a system preset starts as '<name> - Copy', a user preset keeps its name", () => {
    expect(initialSaveName("Vendor PLA", info({ system: true }))).toBe("Vendor PLA - Copy");
    expect(initialSaveName("My PLA", info())).toBe("My PLA");
    expect(initialSaveName("My PLA", info({ alias: "Alias" }))).toBe("My PLA");
    expect(initialSaveName("Bundle PLA", info({ alias: "Bundle Alias", from_bundle: true }))).toBe("Bundle Alias");
  });

  test("the parent row names the system preset or the user preset's inherits", () => {
    expect(saveParent("Vendor PLA", info({ system: true, inherits: "Base" }))).toBe("Vendor PLA");
    expect(saveParent("My PLA", info({ inherits: "Base" }))).toBe("Base");
    expect(saveParent("Root PLA", info())).toBe("");
  });
});
