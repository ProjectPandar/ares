import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { expect, type Page, type TestInfo } from "@playwright/test";
import { build, preview, type PreviewServer } from "vite";
import { normalize, probeGcode } from "./orcaGcode";
import { test } from "./failureDiagnostics";
import type { InstanceKey } from "@ares-slicer/wasm";
import { type PublicScene } from "./planarCutOracle";
import {
  cloneProbeForLane,
  expectCloneScene,
  expectCloneShapes,
  nativeArrangedGcode,
  probeSliced,
  runCloneProbe,
  type CloneMode,
} from "./platerCloneSelectionOracle";

const root = fileURLToPath(new URL("./plater-session-page", import.meta.url));
const fixtures = {
  single: fileURLToPath(new URL("../../tests/parity/planar-cut/clone-single.3mf", import.meta.url)),
  twoInstance: fileURLToPath(new URL("../../tests/parity/planar-cut/clone-two-instance.3mf", import.meta.url)),
  multivolume: fileURLToPath(new URL("../../tests/parity/planar-cut/clone-multivolume.3mf", import.meta.url)),
  configured: fileURLToPath(new URL("../../tests/parity/planar-cut/clone-configured.3mf", import.meta.url)),
  painted: fileURLToPath(new URL("../../tests/parity/planar-cut/clone-painted.3mf", import.meta.url)),
  twoObjects: fileURLToPath(new URL("../../tests/parity/planar-cut/align-front-two-objects.3mf", import.meta.url)),
  nineteen: fileURLToPath(new URL("../../tests/parity/planar-cut/clone-nineteen.3mf", import.meta.url)),
  scaled: fileURLToPath(new URL("../../tests/parity/planar-cut/clone-two-instance-scaled.3mf", import.meta.url)),
};
const lanes = ["official", "seeded"] as const;
type Lane = (typeof lanes)[number];
type Harness = Record<string, (...args: unknown[]) => Promise<unknown>>;

type Case = {
  fixture: string;
  mode: CloneMode;
  count: number;
  arrange: boolean;
  selection?: InstanceKey[];
};

const cases: Record<string, Case> = {
  "clone once": { fixture: fixtures.single, mode: "clone1", count: 1, arrange: false },
  "clone twice": { fixture: fixtures.single, mode: "clone2", count: 2, arrange: false },
  "clone a two-instance object": {
    fixture: fixtures.twoInstance,
    mode: "clone1",
    count: 1,
    arrange: false,
    selection: [
      [0, 0],
      [0, 1],
    ],
  },
  "clone a multi-volume object": { fixture: fixtures.multivolume, mode: "clone1", count: 1, arrange: false },
  "clone a configured object": { fixture: fixtures.configured, mode: "clone1", count: 1, arrange: false },
  "clone a painted object": { fixture: fixtures.painted, mode: "clone1", count: 1, arrange: false },
  "clone twice and arrange the plate": { fixture: fixtures.single, mode: "clone2", count: 2, arrange: true },
  "clone a group once": {
    fixture: fixtures.twoObjects,
    mode: "group1",
    count: 1,
    arrange: false,
    selection: [
      [0, 0],
      [1, 0],
    ],
  },
  "clone a group twice": {
    fixture: fixtures.twoObjects,
    mode: "group2",
    count: 2,
    arrange: false,
    selection: [
      [0, 0],
      [1, 0],
    ],
  },
};

let server: PreviewServer;

test.beforeAll(async () => {
  const outDir = join(test.info().project.outputDir, "plater-clone-selection-page");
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

async function load(page: Page, fixture: string) {
  const name = fixture.split("/").pop()!;
  await call(page, "load", [...readFileSync(fixture)], name);
  return call<PublicScene>(page, "scene");
}

async function expectLane(page: Page, info: TestInfo, lane: Lane, name: string) {
  const probe = cloneProbeForLane(lane);
  const testCase = cases[name];
  test.skip(probe === null, `The ${lane} clone-selection probe was not provisioned`);
  const { receipt, stored } = runCloneProbe(probe!, lane, testCase.mode, testCase.fixture, info);

  const before = await load(page, testCase.fixture);
  const settings = await call(page, "defaultArrangeSettings");
  await call(page, "cloneObjects", testCase.selection ?? [[0, 0]], testCase.count, testCase.arrange, settings);
  const after = await call<PublicScene>(page, "scene");
  writeScene(info, lane, name, before, after);

  if (testCase.arrange) {
    expectCloneShapes(after, receipt);
    expect(probeSliced(receipt), `${lane} ${name} probe slice`).toBe(true);
    const actual = await call<string>(page, "slice", 1);
    const expected = nativeArrangedGcode(stored, lane, info);
    expect(normalize(actual, "Ares"), `${lane} ${name} arranged G-code`).toBe(normalize(expected, "OrcaSlicer"));
    return;
  }

  expectCloneScene(after, receipt);
  if (name === "clone a painted object") {
    // The grafted paint_color facets ride the cloned mesh:
    // every object reports MMU segmentation painting.
    expect(after.objects.map(({ painted }) => painted.color)).toEqual(after.objects.map(() => true));
  }
  expect(probeSliced(receipt), `${lane} ${name} probe slice`).toBe(true);
  const actual = await call<string>(page, "slice", 1);
  const expected = probeGcode(join(info.outputPath("native", lane, testCase.mode), "result.gcode"));
  expect(normalize(actual, "Ares"), `${lane} ${name} whole G-code`).toBe(normalize(expected, "OrcaSlicer"));
}

function writeScene(info: TestInfo, lane: Lane, name: string, before: PublicScene, after: PublicScene) {
  const dir = info.outputPath("scene");
  mkdirSync(dir, { recursive: true });
  writeFileSync(join(dir, `${lane}-${name.replaceAll(" ", "-")}.json`), JSON.stringify({ before, after }));
}

for (const lane of lanes) {
  for (const name of Object.keys(cases)) {
    test(`Clone selection ${name} matches the ${lane} Native source probe`, async ({ page }, info) => {
      await expectLane(page, info, lane, name);
    });
  }
}

const probeCases = [
  {
    name: "paste after delete",
    fixture: fixtures.single,
    mode: "paste_after_delete" as const,
    expected: [[80, 65, 6]],
  },
  {
    name: "paste after cut",
    fixture: fixtures.twoObjects,
    mode: "paste_after_cut" as const,
    expected: [
      [80, 109, 6],
      [200, 139, 6],
    ],
  },
  { name: "build volume epsilon", fixture: fixtures.nineteen, mode: "clone1" as const, expected: [[90, 110, 5]] },
  { name: "first instance hull", fixture: fixtures.scaled, mode: "clone1" as const, expected: [[80, 35, 6]] },
];

for (const lane of lanes) {
  for (const probeCase of probeCases) {
    test(`Clone selection ${probeCase.name} matches the ${lane} Native source probe`, async ({ page }, info) => {
      void page;
      const probe = cloneProbeForLane(lane);
      test.skip(probe === null, `The ${lane} clone-selection probe was not provisioned`);
      const { receipt } = runCloneProbe(probe!, lane, probeCase.mode, probeCase.fixture, info);
      expect(receipt.action?.displacements).toEqual(probeCase.expected);
    });
  }
}
