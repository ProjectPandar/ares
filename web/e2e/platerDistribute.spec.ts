import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { expect, type Page, type TestInfo } from "@playwright/test";
import { build, preview, type PreviewServer } from "vite";
import { normalize, probeGcode } from "./orcaGcode";
import { test } from "./failureDiagnostics";
import { type PublicScene } from "./planarCutOracle";
import {
  distributeProbeForLane,
  expectDistributeScene,
  runDistributeProbe,
  type DistributeMode,
} from "./platerDistributeOracle";

const root = fileURLToPath(new URL("./plater-session-page", import.meta.url));
const fixture = fileURLToPath(new URL("../../tests/parity/planar-cut/distribute-three-objects.3mf", import.meta.url));
const twoPlateFixture = fileURLToPath(
  new URL("../../tests/parity/planar-cut/distribute-three-objects-two-plates.3mf", import.meta.url),
);
const lanes = ["official", "seeded"] as const;
const modes = ["distribute-x", "distribute-y"] as const;
type Lane = (typeof lanes)[number];
type Harness = Record<string, (...args: unknown[]) => Promise<unknown>>;

let server: PreviewServer;

test.beforeAll(async () => {
  const outDir = join(test.info().project.outputDir, "plater-distribute-page");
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

async function load(page: Page, path = fixture, name = "distribute-three-objects.3mf") {
  return call<PublicScene>(page, "load", [...readFileSync(path)], name).then(() => call<PublicScene>(page, "scene"));
}

async function expectLane(page: Page, info: TestInfo, lane: Lane, mode: DistributeMode) {
  const probe = distributeProbeForLane(lane);
  test.skip(probe === null, `The ${lane} distribute probe was not provisioned`);
  const { receipt, gcode } = runDistributeProbe(probe!, lane, mode, fixture, info);

  const before = await load(page);
  expectDistributeScene(before, receipt.before_action);
  await call(page, mode === "distribute-x" ? "distributeX" : "distributeY", [0, 1, 2]);
  const after = await call<PublicScene>(page, "scene");
  writeScene(info, lane, mode, before, after);
  expectDistributeScene(after, receipt.after_action);

  const actual = await call<string>(page, "slice", 1);
  const expected = probeGcode(gcode);
  expect(normalize(actual, "Ares"), `${lane} ${mode} distributed whole G-code`).toBe(normalize(expected, "OrcaSlicer"));
}

function writeScene(info: TestInfo, lane: Lane, mode: DistributeMode, before: PublicScene, after: PublicScene) {
  const dir = info.outputPath("scene");
  mkdirSync(dir, { recursive: true });
  writeFileSync(join(dir, `${lane}-${mode}.json`), JSON.stringify({ before, after }));
}

// Cross-plate witness (two-plate fixture: objects 0-1 on plate 1, object 2
// on plate 2): upstream `can_distribute` counts through
// `get_items_count(type, false)` (GLGizmoAlignment.cpp:719-764), whose
// same-plate check sits only in the `align_parent` branch (:752-761), so a
// selection spanning plates distributes as one set. The Native probe runs
// first and distributes all three entries; Ares asserts the plate split and
// the same distributed matrices. Whole G-code is not compared here: the
// probe slices the whole model as one plate while the session slices per
// plate, so the artifacts differ by construction (see the spec doc).
async function expectTwoPlateLane(page: Page, info: TestInfo, lane: Lane, mode: DistributeMode) {
  const probe = distributeProbeForLane(lane);
  test.skip(probe === null, `The ${lane} distribute probe was not provisioned`);
  const { receipt } = runDistributeProbe(probe!, lane, mode, twoPlateFixture, info);

  const before = await load(page, twoPlateFixture, "distribute-three-objects-two-plates.3mf");
  expect(before.plates).toHaveLength(2);
  expect(before.plates[0].instances).toEqual([before.objects[0].instances[0].id, before.objects[1].instances[0].id]);
  expect(before.plates[1].instances).toEqual([before.objects[2].instances[0].id]);
  expectDistributeScene(before, receipt.before_action);
  await call(page, mode === "distribute-x" ? "distributeX" : "distributeY", [0, 1, 2]);
  const after = await call<PublicScene>(page, "scene");
  expectDistributeScene(after, receipt.after_action);
}

for (const lane of lanes) {
  for (const mode of modes) {
    test(`Distribute ${mode === "distribute-x" ? "left-right" : "front-back"} matches the ${lane} Native source probe`, async ({
      page,
    }, info) => {
      await expectLane(page, info, lane, mode);
    });
    test(`Distribute ${mode === "distribute-x" ? "left-right" : "front-back"} across two plates matches the ${lane} Native source probe`, async ({
      page,
    }, info) => {
      await expectTwoPlateLane(page, info, lane, mode);
    });
  }
}
