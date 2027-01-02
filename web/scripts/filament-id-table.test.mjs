import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { fileURLToPath } from "node:url";

test("FILAMENT_ID_TABLE carries inherited ids of instantiated presets", async () => {
  const root = fileURLToPath(
    new URL("../../OrcaSlicer/resources/profiles/", import.meta.url),
  );
  const child = JSON.parse(
    readFileSync(`${root}Eryone/filament/Eryone ABS.json`, "utf8"),
  );
  const parent = JSON.parse(
    readFileSync(`${root}Eryone/filament/${child.inherits}.json`, "utf8"),
  );
  const expected = child.filament_id ?? parent.filament_id;
  const { FILAMENT_ID_TABLE } =
    await import("../packages/ares-profiles/dist/index.js");
  const row = FILAMENT_ID_TABLE.find((entry) => entry.name === "Eryone ABS");
  assert.equal(row?.filament_id, expected);
  assert.equal(FILAMENT_ID_TABLE.length, 916);
});
