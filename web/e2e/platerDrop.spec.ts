import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { expect, type Page, type TestInfo } from "@playwright/test";
import { build, preview, type PreviewServer } from "vite";
import { normalize } from "./orcaGcode";
import { test } from "./failureDiagnostics";
import { type PublicScene } from "./planarCutOracle";
import { dropProbeForLane, expectDropScene, runDropProbe } from "./platerDropOracle";

const root = fileURLToPath(new URL("./plater-session-page", import.meta.url));
const fixture = fileURLToPath(new URL("../../tests/parity/planar-cut/drop-lifted.3mf", import.meta.url));
const twoFixture = fileURLToPath(new URL("../../tests/parity/planar-cut/drop-two-auto.3mf", import.meta.url));
const twoInstanceFixture = fileURLToPath(
  new URL("../../tests/parity/planar-cut/drop-two-instance.3mf", import.meta.url),
);
const partsInstancesFixture = fileURLToPath(
  new URL("../../tests/parity/planar-cut/drop-parts-instances.3mf", import.meta.url),
);
const lanes = ["official", "seeded"] as const;
type Lane = (typeof lanes)[number];
type Harness = Record<string, (...args: unknown[]) => Promise<unknown>>;

let server: PreviewServer;

test.beforeAll(async () => {
  const outDir = join(test.info().project.outputDir, "plater-drop-page");
  await build({
    root,
    logLevel: "warn",
    build: { outDir, emptyOutDir: true, target: "es2022", chunkSizeWarningLimit: 16_000 },
  });
  server = await preview({ root, logLevel: "warn", build: { outDir }, preview: { host: "127.0.0.1", port: 0 } });
});

test.afterAll(async () => server?.close());

test.beforeEach(async ({ page }) => {
  await page.goto(server.resolvedUrls!.local[0]);
  await expect(page.getByTestId("ready")).toHaveText("ready", { timeout: 60_000 });
});

const call = <T>(page: Page, method: string, ...args: unknown[]) =>
  page.evaluate(([name, values]) => (window as unknown as { plater: Harness }).plater[name](...values), [
    method,
    args,
  ] as const) as Promise<T>;

async function load(page: Page) {
  return call<PublicScene>(page, "load", [...readFileSync(fixture)], "drop-lifted.3mf").then(() =>
    call<PublicScene>(page, "scene"),
  );
}

async function expectLane(page: Page, info: TestInfo, lane: Lane) {
  const probe = dropProbeForLane(lane);
  test.skip(probe === null, `The ${lane} drop probe was not provisioned`);
  const { receipt, gcode } = runDropProbe(probe!, lane, fixture, info);

  const before = await load(page);
  // The lifted object has an empty first layer and cannot be sliced.
  await expect(call(page, "slice", 1)).rejects.toThrow(/empty first layer/);
  await call(page, "dropObjects", [[0, 0]]);
  const after = await call<PublicScene>(page, "scene");
  writeScene(info, lane, before, after);
  expectDropScene(after, receipt);

  const actual = await call<string>(page, "slice", 1);
  const expected = readFileSync(gcode, "utf8");
  expect(normalize(actual, "Ares"), `${lane} dropped whole G-code`).toBe(normalize(expected, "OrcaSlicer"));
}

function writeScene(info: TestInfo, lane: Lane, before: PublicScene, after: PublicScene) {
  const dir = info.outputPath("scene");
  mkdirSync(dir, { recursive: true });
  writeFileSync(join(dir, `${lane}-drop.json`), JSON.stringify({ before, after }));
}

async function expectMultiLane(page: Page, info: TestInfo, lane: Lane) {
  const probe = dropProbeForLane(lane);
  test.skip(probe === null, `The ${lane} drop probe was not provisioned`);
  const { receipt, gcode } = runDropProbe(probe!, lane, twoFixture, info, "drop-multi");
  await call(page, "load", [...readFileSync(twoFixture)], "drop-two-auto.3mf");
  await call(page, "dropObjects", [
    [0, 0],
    [1, 0],
  ]);
  const after = await call<PublicScene>(page, "scene");
  expectDropScene(after, receipt);
  const actual = await call<string>(page, "slice", 1);
  const expected = readFileSync(gcode, "utf8");
  expect(normalize(actual, "Ares"), `${lane} dropped group G-code`).toBe(normalize(expected, "OrcaSlicer"));
}

async function expectInstanceLane(page: Page, info: TestInfo, lane: Lane) {
  const probe = dropProbeForLane(lane);
  test.skip(probe === null, `The ${lane} drop probe was not provisioned`);
  const { receipt, gcode } = runDropProbe(probe!, lane, twoInstanceFixture, info, "drop-instance");
  await call(page, "load", [...readFileSync(twoInstanceFixture)], "drop-two-instance.3mf");
  await call(page, "dropObjects", [[0, 0]]);
  const after = await call<PublicScene>(page, "scene");
  expectDropScene(after, receipt);
  const actual = await call<string>(page, "slice", 1);
  const expected = readFileSync(gcode, "utf8");
  expect(normalize(actual, "Ares"), `${lane} dropped instance G-code`).toBe(normalize(expected, "OrcaSlicer"));
}

async function expectOneLane(page: Page, info: TestInfo, lane: Lane) {
  const probe = dropProbeForLane(lane);
  test.skip(probe === null, `The ${lane} drop probe was not provisioned`);
  const { receipt, gcode } = runDropProbe(probe!, lane, twoFixture, info, "drop-one");
  await call(page, "load", [...readFileSync(twoFixture)], "drop-two-auto.3mf");
  await call(page, "dropObjects", [[0, 0]]);
  const after = await call<PublicScene>(page, "scene");
  expectDropScene(after, receipt);
  const actual = await call<string>(page, "slice", 1);
  const expected = readFileSync(gcode, "utf8");
  expect(normalize(actual, "Ares"), `${lane} dropped one object G-code`).toBe(normalize(expected, "OrcaSlicer"));
}

async function expectPartLane(page: Page, info: TestInfo, lane: Lane) {
  const probe = dropProbeForLane(lane);
  test.skip(probe === null, `The ${lane} drop probe was not provisioned`);
  const { receipt, gcode } = runDropProbe(probe!, lane, partsInstancesFixture, info, "drop-part");
  await call(page, "load", [...readFileSync(partsInstancesFixture)], "drop-parts-instances.3mf");
  await call(page, "dropParts", [[0, 0, 1]]);
  const after = await call<PublicScene>(page, "scene");
  expectDropScene(after, receipt);
  const actual = await call<string>(page, "slice", 1);
  const expected = readFileSync(gcode, "utf8");
  expect(normalize(actual, "Ares"), `${lane} dropped part G-code`).toBe(normalize(expected, "OrcaSlicer"));
}

for (const lane of lanes) {
  test(`Drop matches the ${lane} Native source probe`, async ({ page }, info) => {
    await expectLane(page, info, lane);
  });
  test(`Multi-object Drop matches the ${lane} Native source probe`, async ({ page }, info) => {
    await expectMultiLane(page, info, lane);
  });
  test(`Instance Drop matches the ${lane} Native source probe`, async ({ page }, info) => {
    await expectInstanceLane(page, info, lane);
  });
  test(`Single-object Drop grounds unselected Auto-Drop objects on ${lane}`, async ({ page }, info) => {
    await expectOneLane(page, info, lane);
  });
  test(`Multi-instance part Drop matches the ${lane} Native source probe`, async ({ page }, info) => {
    await expectPartLane(page, info, lane);
  });
}
