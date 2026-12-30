import { createHash } from "node:crypto";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { expect, type Page, type TestInfo } from "@playwright/test";
import { build, preview, type PreviewServer } from "vite";
import { normalize, probeGcode } from "./orcaGcode";
import { test } from "./failureDiagnostics";
import { type PublicScene } from "./planarCutOracle";
import { alignZProbeForLane, expectAlignZScene, runAlignZProbe, type AlignZMode } from "./platerAlignZOracle";

const root = fileURLToPath(new URL("./plater-session-page", import.meta.url));
const fixture = fileURLToPath(new URL("../../tests/parity/planar-cut/align-z-two-objects.3mf", import.meta.url));
// The tracked fixture is Native-written (resaved by the official oracle in
// control mode) and frozen by sha256: a Native resave is not
// byte-deterministic, so regeneration re-freezes rather than reproduces.
const fixtureSha256 = "3877b0e8c38c8b01cb6fc91e66038c6d291d3fcf8319b7c36503d7a0f340b0bf";
const lanes = ["official", "seeded"] as const;
const modes = ["align-bottom", "align-top"] as const;
type Lane = (typeof lanes)[number];
type Harness = Record<string, (...args: unknown[]) => Promise<unknown>>;

let server: PreviewServer;

test.beforeAll(async () => {
  expect(createHash("sha256").update(readFileSync(fixture)).digest("hex"), "tracked align-z fixture sha256").toBe(
    fixtureSha256,
  );
  const outDir = join(test.info().project.outputDir, "plater-align-z-page");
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
  return call<PublicScene>(page, "load", [...readFileSync(fixture)], "align-z-two-objects.3mf").then(() =>
    call<PublicScene>(page, "scene"),
  );
}

async function expectLane(page: Page, info: TestInfo, lane: Lane, mode: AlignZMode) {
  const probe = alignZProbeForLane(lane);
  test.skip(probe === null, `The ${lane} align-z probe was not provisioned`);
  const { receipt, gcode } = runAlignZProbe(probe!, lane, mode, fixture, info);

  const before = await load(page);
  expectAlignZScene(before, receipt.before_action);
  await call(page, mode === "align-bottom" ? "alignBottom" : "alignTop", [0, 1]);
  const after = await call<PublicScene>(page, "scene");
  writeScene(info, lane, mode, before, after);
  expectAlignZScene(after, receipt.after_action);

  const actual = await call<string>(page, "slice", 1);
  const expected = probeGcode(gcode);
  expect(normalize(actual, "Ares"), `${lane} ${mode} aligned whole G-code`).toBe(normalize(expected, "OrcaSlicer"));
}

function writeScene(info: TestInfo, lane: Lane, mode: AlignZMode, before: PublicScene, after: PublicScene) {
  const dir = info.outputPath("scene");
  mkdirSync(dir, { recursive: true });
  writeFileSync(join(dir, `${lane}-${mode}.json`), JSON.stringify({ before, after }));
}

for (const lane of lanes) {
  for (const mode of modes) {
    test(`Align ${mode === "align-bottom" ? "bottom" : "top"} matches the ${lane} Native source probe`, async ({
      page,
    }, info) => {
      await expectLane(page, info, lane, mode);
    });
  }
}
