import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { expect, type Page, type TestInfo } from "@playwright/test";
import { build, preview, type PreviewServer } from "vite";
import { test } from "./failureDiagnostics";
import { type PublicScene } from "./planarCutOracle";
import {
  alignCrossPlateProbeForLane,
  expectCrossPlateScene,
  runAlignCrossPlateProbe,
  type CrossPlateMode,
} from "./platerAlignCrossPlateOracle";

const root = fileURLToPath(new URL("./plater-session-page", import.meta.url));
const fixture = fileURLToPath(
  new URL("../../tests/parity/planar-cut/align-cross-plate-two-objects.3mf", import.meta.url),
);
const lanes = ["official", "seeded"] as const;
const modes = ["align-front", "center-multi"] as const;
type Lane = (typeof lanes)[number];
type Harness = Record<string, (...args: unknown[]) => Promise<unknown>>;

let server: PreviewServer;

test.beforeAll(async () => {
  const outDir = join(test.info().project.outputDir, "plater-align-cross-plate-page");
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
  await call(page, "load", [...readFileSync(fixture)], "align-cross-plate-two-objects.3mf");
  return call<PublicScene>(page, "scene");
}

function expectPlateSplit(scene: PublicScene) {
  expect(scene.plates).toHaveLength(2);
  expect(scene.plates[0].instances).toEqual([scene.objects[0].instances[0].id]);
  expect(scene.plates[1].instances).toEqual([scene.objects[1].instances[0].id]);
}

// Cross-plate witness (two-plate fixture: object 0 on plate 1, object 1 on
// plate 2): upstream `can_align` counts through `get_items_count(type,
// false)` (GLGizmoAlignment.cpp:719-764), whose same-plate check sits only
// in the `align_parent` branch (:752-761), and `Selection::center`
// (Selection.cpp:539-552) targets the selected plate with no same-plate
// check, so a selection spanning plates aligns and centers as one set. The
// Native probe runs first and applies both actions across the plates; the
// session asserts the plate split and the same matrices. Whole G-code is
// not compared here: the probe slices the whole model as one plate while
// the session slices per plate, so the artifacts differ by construction
// (see the spec doc).
async function expectLane(page: Page, info: TestInfo, lane: Lane, mode: CrossPlateMode) {
  const probe = alignCrossPlateProbeForLane(lane);
  test.skip(probe === null, `The ${lane} align-cross-plate probe was not provisioned`);
  const { receipt } = runAlignCrossPlateProbe(probe!, lane, mode, fixture, info);

  const before = await load(page);
  expectPlateSplit(before);
  expectCrossPlateScene(before, receipt.before_action);
  await call(page, mode === "align-front" ? "alignFront" : "centerObjects", [0, 1]);
  const after = await call<PublicScene>(page, "scene");
  writeScene(info, lane, mode, before, after);
  expectPlateSplit(after);
  expectCrossPlateScene(after, receipt.after_action);
}

function writeScene(info: TestInfo, lane: Lane, mode: CrossPlateMode, before: PublicScene, after: PublicScene) {
  const dir = info.outputPath("scene");
  mkdirSync(dir, { recursive: true });
  writeFileSync(join(dir, `${lane}-${mode}.json`), JSON.stringify({ before, after }));
}

for (const lane of lanes) {
  for (const mode of modes) {
    test(`Align and Center across two plates match the ${lane} Native source probe (${mode})`, async ({
      page,
    }, info) => {
      await expectLane(page, info, lane, mode);
    });
  }
}
