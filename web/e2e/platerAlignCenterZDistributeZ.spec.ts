import { createHash } from "node:crypto";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { expect, type Page, type TestInfo } from "@playwright/test";
import { build, preview, type PreviewServer } from "vite";
import { normalize, probeGcode } from "./orcaGcode";
import { test } from "./failureDiagnostics";
import { type PublicScene } from "./planarCutOracle";
import {
  alignCenterZDistributeZProbeForLane,
  expectAlignCenterZDistributeZScene,
  runAlignCenterZDistributeZProbe,
  type AlignCenterZDistributeZMode,
} from "./platerAlignCenterZDistributeZOracle";

const root = fileURLToPath(new URL("./plater-session-page", import.meta.url));
const fixture = fileURLToPath(
  new URL("../../tests/parity/planar-cut/align-centerz-distributez-three-objects.3mf", import.meta.url),
);
// The tracked fixture is Native-written (resaved by the official oracle in
// control mode) and frozen by sha256: a Native resave is not
// byte-deterministic, so regeneration re-freezes rather than reproduces.
const fixtureSha256 = "65c11538288f6e1f820ad1627b9c46a7b8d8d1a3be61bf84d75a99f95a1b6054";
const lanes = ["official", "seeded"] as const;
const modes = ["align-center-z", "distribute-z"] as const;
type Lane = (typeof lanes)[number];
type Harness = Record<string, (...args: unknown[]) => Promise<unknown>>;

let server: PreviewServer;

test.beforeAll(async () => {
  expect(
    createHash("sha256").update(readFileSync(fixture)).digest("hex"),
    "tracked align-centerz-distributez fixture sha256",
  ).toBe(fixtureSha256);
  const outDir = join(test.info().project.outputDir, "plater-align-centerz-distributez-page");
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
  return call<PublicScene>(
    page,
    "load",
    [...readFileSync(fixture)],
    "align-centerz-distributez-three-objects.3mf",
  ).then(() => call<PublicScene>(page, "scene"));
}

async function expectLane(page: Page, info: TestInfo, lane: Lane, mode: AlignCenterZDistributeZMode) {
  const probe = alignCenterZDistributeZProbeForLane(lane);
  test.skip(probe === null, `The ${lane} align-centerz-distributez probe was not provisioned`);
  const { receipt, gcode } = runAlignCenterZDistributeZProbe(probe!, lane, mode, fixture, info);

  const before = await load(page);
  expectAlignCenterZDistributeZScene(before, receipt.before_action);
  await call(page, mode === "align-center-z" ? "alignCenterZ" : "distributeZ", [0, 1, 2]);
  const after = await call<PublicScene>(page, "scene");
  writeScene(info, lane, mode, before, after);
  expectAlignCenterZDistributeZScene(after, receipt.after_action);

  const actual = await call<string>(page, "slice", 1);
  const expected = probeGcode(gcode);
  expect(normalize(actual, "Ares"), `${lane} ${mode} whole G-code`).toBe(normalize(expected, "OrcaSlicer"));
}

function writeScene(
  info: TestInfo,
  lane: Lane,
  mode: AlignCenterZDistributeZMode,
  before: PublicScene,
  after: PublicScene,
) {
  const dir = info.outputPath("scene");
  mkdirSync(dir, { recursive: true });
  writeFileSync(join(dir, `${lane}-${mode}.json`), JSON.stringify({ before, after }));
}

for (const lane of lanes) {
  for (const mode of modes) {
    test(`${mode === "align-center-z" ? "Align top-bottom center" : "Distribute top-bottom"} matches the ${lane} Native source probe`, async ({
      page,
    }, info) => {
      await expectLane(page, info, lane, mode);
    });
  }
}
