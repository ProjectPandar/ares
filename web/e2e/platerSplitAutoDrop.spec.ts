import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { expect, type Page, type TestInfo } from "@playwright/test";
import { build, preview, type PreviewServer } from "vite";
import { normalize, probeGcode } from "./orcaGcode";
import { test } from "./failureDiagnostics";
import { type PublicScene } from "./planarCutOracle";
import { expectSplitScene, lastBodyFloating, runSplitProbe, splitProbeForLane } from "./platerSplitOracle";

const root = fileURLToPath(new URL("./plater-session-page", import.meta.url));
const fixtures = {
  auto: "",
  off: fileURLToPath(new URL("../../tests/parity/planar-cut/split-floating-off.3mf", import.meta.url)),
  second: fileURLToPath(new URL("../../tests/parity/planar-cut/split-floating-second.3mf", import.meta.url)),
};
const lanes = ["official", "seeded"] as const;
type Lane = (typeof lanes)[number];
type ProbeMode = "objects" | "objects-keep-z";
type Harness = Record<string, (...args: unknown[]) => Promise<unknown>>;

let server: PreviewServer;

test.beforeAll(async () => {
  const outDir = join(test.info().project.outputDir, "plater-split-auto-drop-page");
  fixtures.auto = join(test.info().project.outputDir, "last-body-floating.3mf");
  mkdirSync(test.info().project.outputDir, { recursive: true });
  writeFileSync(fixtures.auto, lastBodyFloating());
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

async function load(page: Page, fixture: keyof typeof fixtures) {
  await call(page, "load", [...readFileSync(fixtures[fixture])], `${fixture}.3mf`);
}

async function isolatedGcode(page: Page, fixture: keyof typeof fixtures, keepZ: boolean, target: number) {
  await load(page, fixture);
  await call(page, "splitToObjects", 0, keepZ);
  const after = await call<PublicScene>(page, "scene");
  for (let index = after.objects.length - 1; index >= 0; index -= 1) {
    if (index !== target) await call(page, "deleteObject", index);
  }
  return call<string>(page, "slice", 1);
}

async function expectLane(
  page: Page,
  info: TestInfo,
  lane: Lane,
  fixture: keyof typeof fixtures,
  mode: ProbeMode,
  keepZ: boolean,
) {
  const probe = splitProbeForLane(lane);
  test.skip(probe === null, `The ${lane} split probe was not provisioned`);
  const { receipt } = runSplitProbe(probe!, lane, mode, fixtures[fixture], info);
  await load(page, fixture);
  await call(page, "splitToObjects", 0, keepZ);
  const after = await call<PublicScene>(page, "scene");
  const dir = info.outputPath("scene");
  mkdirSync(dir, { recursive: true });
  writeFileSync(join(dir, `${lane}-${fixture}-${mode}.json`), JSON.stringify(after));
  expectSplitScene(after, receipt.after_split.objects);
  for (let index = 0; index < after.objects.length; index += 1) {
    const actual = await isolatedGcode(page, fixture, keepZ, index);
    const expected = probeGcode(receipt.slices[index].path!);
    expect(normalize(actual, "Ares"), `${lane} ${fixture} ${mode} object ${index}`).toBe(
      normalize(expected, "OrcaSlicer"),
    );
  }
}

for (const lane of lanes) {
  test(`Split-to-objects Yes keeps floating Z on ${lane}`, async ({ page }, info) => {
    await expectLane(page, info, lane, "auto", "objects-keep-z", true);
  });
  test(`Split-to-objects No grounds floating results on ${lane}`, async ({ page }, info) => {
    await expectLane(page, info, lane, "auto", "objects", false);
  });
  test(`Split-to-objects grounds with source Auto Drop off on ${lane}`, async ({ page }, info) => {
    await expectLane(page, info, lane, "off", "objects", false);
  });
  test(`Split-to-objects checks instance 0 only on ${lane}`, async ({ page }, info) => {
    await expectLane(page, info, lane, "second", "objects", false);
  });
}
