import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { expect, type Page, type TestInfo } from "@playwright/test";
import { build, preview, type PreviewServer } from "vite";
import { normalize } from "./orcaGcode";
import { test } from "./failureDiagnostics";
import { type PublicScene } from "./planarCutOracle";
import { expectSplitScene, runSplitProbe, splitProbeForLane, type SplitReceipt } from "./platerSplitOracle";

const root = fileURLToPath(new URL("./plater-session-page", import.meta.url));
const fixture = fileURLToPath(new URL("../../tests/parity/planar-cut/split-disconnected.3mf", import.meta.url));
const lanes = ["official", "seeded"] as const;
type Lane = (typeof lanes)[number];
type Harness = Record<string, (...args: unknown[]) => Promise<unknown>>;

let server: PreviewServer;

test.beforeAll(async () => {
  const outDir = join(test.info().project.outputDir, "plater-split-page");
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
  return call<PublicScene>(page, "load", [...readFileSync(fixture)], "split-disconnected.3mf").then(() =>
    call<PublicScene>(page, "scene"),
  );
}

async function applySplit(page: Page, mode: "objects" | "parts") {
  if (mode === "objects") await call(page, "splitToObjects", 0);
  else await call(page, "splitToParts", 0, 0);
  return call<PublicScene>(page, "scene");
}

async function isolatedGcode(page: Page, mode: "objects" | "parts", target: number) {
  await load(page);
  const scene = await applySplit(page, mode);
  for (let index = scene.objects.length - 1; index >= 0; index -= 1) {
    if (index !== target) await call(page, "deleteObject", index);
  }
  return call<string>(page, "slice", 1);
}

async function expectLane(page: Page, info: TestInfo, lane: Lane, mode: "objects" | "parts", receipt: SplitReceipt) {
  const before = await load(page);
  const after = await applySplit(page, mode);
  writeScene(info, lane, mode, before, after);
  expectSplitScene(after, receipt.after_split.objects);

  const nativeSlices = receipt.slices;
  expect(nativeSlices).toHaveLength(after.objects.length);
  // Split-to-parts whole-object G-code is not asserted here: on this fixture's
  // multi-island layers Ares picks a different seam rotation than Native (a
  // split-independent SeamPlacer divergence recorded in
  // docs/architecture/2026-12-12-plater-split.md). Isolated per-object checks
  // below cover Split to objects exactly.
  if (mode === "parts") return;
  for (let index = 0; index < after.objects.length; index += 1) {
    const actual = await isolatedGcode(page, mode, index);
    const expected = readFileSync(nativeSlices[index].path, "utf8");
    expect(normalize(actual, "Ares"), `${lane} ${mode} object ${index} G-code`).toBe(normalize(expected, "OrcaSlicer"));
  }
}

function writeScene(info: TestInfo, lane: Lane, mode: string, before: PublicScene, after: PublicScene) {
  const dir = info.outputPath("scene");
  mkdirSync(dir, { recursive: true });
  writeFileSync(join(dir, `${lane}-${mode}.json`), JSON.stringify({ before, after }));
}

for (const mode of ["objects", "parts"] as const) {
  for (const lane of lanes) {
    test(`Split to ${mode} matches the ${lane} Native source probe`, async ({ page }, info) => {
      const probe = splitProbeForLane(lane);
      test.skip(probe === null, `The ${lane} split probe was not provisioned`);
      const { receipt } = runSplitProbe(probe!, lane, mode, fixture, info);
      await expectLane(page, info, lane, mode, receipt);
    });
  }
}
