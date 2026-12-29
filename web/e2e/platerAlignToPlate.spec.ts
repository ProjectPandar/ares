import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { expect, type Page, type TestInfo } from "@playwright/test";
import { build, preview, type PreviewServer } from "vite";
import { normalize, probeGcode } from "./orcaGcode";
import { test } from "./failureDiagnostics";
import { type PublicScene } from "./planarCutOracle";
import {
  alignToPlateProbeForLane,
  expectAlignToPlateScene,
  runAlignToPlateProbe,
  type AlignToPlateMode,
} from "./platerAlignToPlateOracle";

const root = fileURLToPath(new URL("./plater-session-page", import.meta.url));
const twoObjects = fileURLToPath(new URL("../../tests/parity/planar-cut/align-front-two-objects.3mf", import.meta.url));
const oneObject = fileURLToPath(
  new URL("../../tests/parity/planar-cut/align-to-plate-one-object.3mf", import.meta.url),
);
const lanes = ["official", "seeded"] as const;
const modes = [
  "align-left-to-plate",
  "align-right-to-plate",
  "align-front-to-plate",
  "align-back-to-plate",
  "align-centerx-to-plate",
  "align-centery-to-plate",
] as const;
const alignTypeByMode: Record<AlignToPlateMode, string> = {
  "align-left-to-plate": "left",
  "align-right-to-plate": "right",
  "align-front-to-plate": "front",
  "align-back-to-plate": "back",
  "align-centerx-to-plate": "centerX",
  "align-centery-to-plate": "centerY",
};
type Lane = (typeof lanes)[number];
type Harness = Record<string, (...args: unknown[]) => Promise<unknown>>;

let server: PreviewServer;

test.beforeAll(async () => {
  const outDir = join(test.info().project.outputDir, "plater-align-to-plate-page");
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

async function load(page: Page, fixture: string, name: string) {
  return call<PublicScene>(page, "load", [...readFileSync(fixture)], name).then(() => call<PublicScene>(page, "scene"));
}

async function expectLane(
  page: Page,
  info: TestInfo,
  lane: Lane,
  mode: AlignToPlateMode,
  fixture: string,
  name: string,
  objects: number[],
) {
  const probe = alignToPlateProbeForLane(lane);
  test.skip(probe === null, `The ${lane} align-to-plate probe was not provisioned`);
  const { receipt, gcode } = runAlignToPlateProbe(probe!, lane, mode, fixture, info);

  const before = await load(page, fixture, name);
  expectAlignToPlateScene(before, receipt.before_action);
  await call(page, "alignToPlate", alignTypeByMode[mode], objects);
  const after = await call<PublicScene>(page, "scene");
  writeScene(info, lane, mode, fixture, before, after);
  expectAlignToPlateScene(after, receipt.after_action);

  const actual = await call<string>(page, "slice", 1);
  const expected = probeGcode(gcode);
  expect(normalize(actual, "Ares"), `${lane} ${mode} whole G-code`).toBe(normalize(expected, "OrcaSlicer"));
}

function writeScene(
  info: TestInfo,
  lane: Lane,
  mode: string,
  fixture: string,
  before: PublicScene,
  after: PublicScene,
) {
  const dir = info.outputPath("scene");
  mkdirSync(dir, { recursive: true });
  const tag = fixture.endsWith("one-object.3mf") ? "one" : "two";
  writeFileSync(join(dir, `${lane}-${mode}-${tag}.json`), JSON.stringify({ before, after }));
}

for (const lane of lanes) {
  for (const mode of modes) {
    test(`align to plate ${mode} matches the ${lane} Native source probe`, async ({ page }, info) => {
      await expectLane(page, info, lane, mode, twoObjects, "align-front-two-objects.3mf", [0, 1]);
    });
  }
  // The single-instance case the selection menu can never reach:
  // plate mode is the only align the gizmo panel offers there.
  test(`align left to plate on one instance matches the ${lane} Native source probe`, async ({ page }, info) => {
    await expectLane(page, info, lane, "align-left-to-plate", oneObject, "align-to-plate-one-object.3mf", [0]);
  });
}
