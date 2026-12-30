import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { expect, type Page, type TestInfo } from "@playwright/test";
import { build, preview, type PreviewServer } from "vite";
import { normalize, probeGcode } from "./orcaGcode";
import { test } from "./failureDiagnostics";
import { type PublicScene } from "./planarCutOracle";
import {
  expectPrintableAutoDropScene,
  printableAutoDropProbeForLane,
  probeSliced,
  runPrintableAutoDropProbe,
  type PrintableAutoDropMode,
} from "./platerPrintableAutoDropOracle";

const root = fileURLToPath(new URL("./plater-session-page", import.meta.url));
const fixtures = {
  grounded: fileURLToPath(new URL("../../tests/parity/planar-cut/align-front-two-objects.3mf", import.meta.url)),
  floatingTwo: fileURLToPath(
    new URL("../../tests/parity/planar-cut/printable-auto-drop-floating-two.3mf", import.meta.url),
  ),
  unprintableFirst: fileURLToPath(
    new URL("../../tests/parity/planar-cut/printable-auto-drop-unprintable-first.3mf", import.meta.url),
  ),
  twoInstance: fileURLToPath(
    new URL("../../tests/parity/planar-cut/printable-auto-drop-two-instance.3mf", import.meta.url),
  ),
  floatingOne: fileURLToPath(
    new URL("../../tests/parity/planar-cut/printable-auto-drop-floating-one.3mf", import.meta.url),
  ),
};
const lanes = ["official", "seeded"] as const;
type Lane = (typeof lanes)[number];
type Harness = Record<string, (...args: unknown[]) => Promise<unknown>>;

type Case = {
  fixture: string;
  mode: PrintableAutoDropMode;
  act: (page: Page) => Promise<unknown>;
};

const cases: Record<string, Case> = {
  "printable off by object item": {
    fixture: fixtures.grounded,
    mode: "toggle-printable-object0",
    act: (page) => call(page, "togglePrintable", 0, undefined),
  },
  "printable off by instance item": {
    fixture: fixtures.twoInstance,
    mode: "toggle-printable-instance0-1",
    act: (page) => call(page, "togglePrintable", 0, 1),
  },
  "printable back on": {
    fixture: fixtures.unprintableFirst,
    mode: "toggle-printable-object0",
    act: (page) => call(page, "togglePrintable", 0, undefined),
  },
  "auto-drop on grounds a floating object": {
    fixture: fixtures.floatingOne,
    mode: "toggle-auto-drop-object0",
    act: (page) => call(page, "toggleAutoDrop", [0]),
  },
  "auto-drop off does not move": {
    fixture: fixtures.grounded,
    mode: "toggle-auto-drop-object0",
    act: (page) => call(page, "toggleAutoDrop", [0]),
  },
  "multi-object printable on over mixed states": {
    fixture: fixtures.unprintableFirst,
    mode: "set-printable-all-true",
    act: (page) => call(page, "setPrintable", [0, 1], true),
  },
  "multi-object printable off": {
    fixture: fixtures.grounded,
    mode: "set-printable-all-false",
    act: (page) => call(page, "setPrintable", [0, 1], false),
  },
  "multi-object auto-drop on does not ground": {
    fixture: fixtures.floatingTwo,
    mode: "set-auto-drop-all-true",
    act: (page) => call(page, "setAutoDrop", [0, 1], true),
  },
  "multi-object auto-drop off": {
    fixture: fixtures.grounded,
    mode: "set-auto-drop-all-false",
    act: (page) => call(page, "setAutoDrop", [0, 1], false),
  },
};

let server: PreviewServer;

test.beforeAll(async () => {
  const outDir = join(test.info().project.outputDir, "plater-printable-auto-drop-page");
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
  const probe = printableAutoDropProbeForLane(lane);
  const testCase = cases[name];
  test.skip(probe === null, `The ${lane} printable-auto-drop probe was not provisioned`);
  const { receipt, gcode } = runPrintableAutoDropProbe(probe!, lane, testCase.mode, testCase.fixture, info);

  const before = await load(page, testCase.fixture);
  await testCase.act(page);
  const after = await call<PublicScene>(page, "scene");
  writeScene(info, lane, name, before, after);
  expectPrintableAutoDropScene(after, receipt);

  if (probeSliced(receipt)) {
    const actual = await call<string>(page, "slice", 1);
    const expected = probeGcode(gcode);
    expect(normalize(actual, "Ares"), `${lane} ${name} whole G-code`).toBe(normalize(expected, "OrcaSlicer"));
  } else {
    // Floating (multi setter does not ground) or fully unprintable: the
    // Ares session refuses the same slice the probe could not produce.
    await expect(call(page, "slice", 1)).rejects.toThrow();
  }
}

function writeScene(info: TestInfo, lane: Lane, name: string, before: PublicScene, after: PublicScene) {
  const dir = info.outputPath("scene");
  mkdirSync(dir, { recursive: true });
  writeFileSync(join(dir, `${lane}-${name.replaceAll(" ", "-")}.json`), JSON.stringify({ before, after }));
}

for (const lane of lanes) {
  for (const name of Object.keys(cases)) {
    test(`Printable/Auto-Drop ${name} matches the ${lane} Native source probe`, async ({ page }, info) => {
      await expectLane(page, info, lane, name);
    });
  }
}
