import { beforeEach, describe, expect, test } from "bun:test";

const store = new Map();
globalThis.localStorage = {
  getItem: (key) => store.get(key) ?? null,
  setItem: (key, value) => store.set(key, String(value)),
  removeItem: (key) => store.delete(key),
};
const { loadSavedPresets, savePresetDocuments, takeSavedPresetNotice } =
  await import("../app/src/state/persistence.ts");
const key = "ares.filamentPresets";
const doc = (name, extra = {}) =>
  JSON.stringify({
    name,
    from: "User",
    inherits: "",
    version: "2.5.5.0",
    filament_settings_id: [name],
    ...extra,
  });

describe("saved preset storage", () => {
  beforeEach(() => {
    store.clear();
    takeSavedPresetNotice();
  });

  test("a damaged or project-scoped document is skipped and kept while the others load", () => {
    const good = doc("Good");
    const broken = "{not json";
    const project = doc("Project", { from: "project" });
    store.set(key, JSON.stringify({ version: 1, documents: [good, broken, project] }));
    expect(loadSavedPresets("filament")).toEqual([good]);
    expect(store.get(key)).toContain(broken);
    expect(takeSavedPresetNotice()).toContain("2 stored filament preset documents were skipped.");
  });

  test("saving a new document keeps unreadable stored entries", () => {
    store.set(key, JSON.stringify({ version: 1, documents: ["{not json", doc("Old")] }));
    const added = doc("Added");
    savePresetDocuments("filament", [added]);
    const saved = JSON.parse(store.get(key)).documents;
    expect(saved).toContain("{not json");
    expect(saved).toContain(added);
    expect(saved.some((text) => text.includes('"Old"'))).toBe(false);
  });
});
