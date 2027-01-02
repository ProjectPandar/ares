import { copyFileSync, mkdirSync, rmSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { build, preview, type PreviewServer } from "vite";
import { test } from "./failureDiagnostics";
import { systemPresetCatalog } from "./systemPresetCatalog";

const web = fileURLToPath(new URL("../", import.meta.url));
const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
const artifacts = fileURLToPath(new URL("../../target/web-e2e/slice-pool/", import.meta.url));
const fixtures = `${web}e2e/fixtures/slicePool/`;
const profiles = {
  kind: "profiles",
  catalogJson: "system",
  selection: { from_project: true, load_and_select: "always" },
} as const;
type Pool = {
  poolRun: (spec: unknown) => Promise<PoolResult>;
  poolAbort: (spec: unknown) => Promise<PoolResult & { lateAnswers: number; next: number[] }>;
};
type PlateResult = { ok: true; answer: unknown; preview: unknown } | { ok: false; error: { message: string } };
type PoolResult = {
  order: number[];
  plates: Record<number, PlateResult>;
  exportSliced?: string;
  abortMessage?: string;
  helperWorkers: number;
};
const run = (page: Page, spec: unknown) =>
  page.evaluate((value) => (window as unknown as { pool: Pool }).pool.poolRun(value), spec);
const abort = (page: Page, spec: unknown) =>
  page.evaluate((value) => (window as unknown as { pool: Pool }).pool.poolAbort(value), spec);

let server: PreviewServer | undefined;

test.beforeAll(async () => {
  rmSync(artifacts, { recursive: true, force: true });
  mkdirSync(artifacts, { recursive: true });
  const page = `${artifacts}page/`;
  await build({
    root: `${web}e2e/slice-pool-page`,
    logLevel: "warn",
    build: { outDir: page, emptyOutDir: true, target: "es2022", chunkSizeWarningLimit: 16_000 },
  });
  writeFileSync(`${page}system-presets.json`, await systemPresetCatalog());
  copyFileSync(`${fixtures}six-plates.3mf`, `${page}six-plates.3mf`);
  copyFileSync(`${fixtures}error-plate.3mf`, `${page}error-plate.3mf`);
  copyFileSync(`${repositoryRoot}tests/parity/ordered-brim-owner/plate2-tower-brim.3mf`, `${page}two-plates.3mf`);
  copyFileSync(`${repositoryRoot}target/web-e2e/panic-probe/ares_wasm_bg.wasm`, `${page}probe.wasm`);
  copyFileSync(`${repositoryRoot}target/web-e2e/panic-probe/worker.js`, `${page}probe-worker.js`);
  server = await preview({
    root: `${web}e2e/slice-pool-page`,
    logLevel: "warn",
    build: { outDir: page },
    preview: {
      host: "127.0.0.1",
      port: 0,
      strictPort: true,
      headers: {
        "Cross-Origin-Opener-Policy": "same-origin",
        "Cross-Origin-Embedder-Policy": "require-corp",
      },
    },
  });
});

test.afterAll(async () => {
  if (server) await server.close();
});

test.beforeEach(async ({ page }) => {
  await page.goto(server!.resolvedUrls!.local[0]);
  await expect(page.getByTestId("ready")).toHaveText("ready", { timeout: 60_000 });
});

test("one and three engines give the same answers, preview and sliced-file export", async ({ page }) => {
  test.setTimeout(600_000);
  const plates = [1, 2, 3, 4, 5, 6];
  const spec = { fixture: "six-plates.3mf", plates, request: profiles };
  const one = await run(page, { ...spec, engines: 1 });
  const three = await run(page, { ...spec, engines: 3 });
  console.log(
    "PLATES",
    JSON.stringify(Object.fromEntries(plates.map((p) => [p, one.plates[p]?.ok ? "ok" : one.plates[p]]))),
  );
  expect(one.helperWorkers).toBe(0);
  expect(three.helperWorkers).toBeGreaterThan(0);
  expect(three.exportSliced).toBe(one.exportSliced);
  for (const plate of plates) {
    expect(one.plates[plate]?.ok, `plate ${plate} sliced`).toBe(true);
    expect(three.plates[plate], `plate ${plate}`).toEqual(one.plates[plate]);
  }
  // Plate 6 uses the mixed filament, whose statistics and colours differ from its physical components.
  const mixed = one.plates[6];
  expect(mixed?.ok).toBe(true);
  if (!mixed?.ok) throw new Error("mixed-filament plate did not slice");
  const mixedAnswer = mixed.answer as {
    toolpaths: { filamentLegend: { rows: unknown[]; filamentColors: number[][] } };
  };
  expect(mixedAnswer.toolpaths.filamentLegend.rows.length).toBe(2);
  expect(mixedAnswer.toolpaths.filamentLegend.filamentColors.length).toBe(3);
  writeFileSync(`${artifacts}result.json`, `${JSON.stringify({ one, three }, null, 2)}\n`);
});

test("a moved object is in the helper's G-code", async ({ page }) => {
  test.setTimeout(300_000);
  const spec = { fixture: "two-plates.3mf", plates: [1, 2], request: profiles };
  const one = await run(page, { ...spec, engines: 1, move: [1, 0, 20, 0, 0] });
  const three = await run(page, { ...spec, engines: 3, move: [1, 0, 20, 0, 0] });
  const unmoved = await run(page, { ...spec, engines: 1 });
  expect(three.helperWorkers).toBeGreaterThan(0);
  expect(three.plates[2]).toEqual(one.plates[2]);
  expect((one.plates[2] as { answer: { gcode: string } }).answer.gcode).not.toBe(
    (unmoved.plates[2] as { answer: { gcode: string } }).answer.gcode,
  );
});

test("abort after the first plate terminates helpers, drops late answers and the next slice works", async ({
  page,
}) => {
  test.setTimeout(300_000);
  const result = await abort(page, {
    fixture: "two-plates.3mf",
    engines: 3,
    plates: [1, 2],
    request: profiles,
    abortAfter: 1,
  });
  expect(result.helperWorkers).toBeGreaterThan(0);
  expect(result.order.length).toBe(1);
  expect(result.abortMessage).toContain("abort");
  expect(result.lateAnswers).toBe(0);
  expect(result.next).toEqual([1]);
  await expect.poll(() => page.workers().length).toBe(0);
});

test("a crashed helper puts its plate back to the main engine", async ({ page }) => {
  test.setTimeout(300_000);
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  const spec = { fixture: "two-plates.3mf", plates: [1, 2], request: profiles };
  const normal = await run(page, { ...spec, engines: 1 });
  const crashed = await run(page, { ...spec, engines: 3, helperProbe: true });
  expect(crashed.helperWorkers).toBeGreaterThan(0);
  expect(crashed.plates[1]?.ok).toBe(true);
  expect(crashed.plates[2]?.ok).toBe(true);
  expect(crashed.exportSliced).toBe(normal.exportSliced);
  expect(errors).toEqual([]);
});

test("a plate slice error matches one engine while the other plates arrive", async ({ page }) => {
  test.setTimeout(300_000);
  const spec = { fixture: "error-plate.3mf", request: profiles };
  const single = await run(page, { ...spec, plates: [2], engines: 1 });
  const one = await run(page, { ...spec, plates: [1, 2], engines: 1 });
  const three = await run(page, { ...spec, plates: [1, 2], engines: 3 });
  expect(single.plates[2]?.ok).toBe(false);
  expect(three.plates[2]?.ok).toBe(false);
  expect((three.plates[2] as { error: { message: string } }).error.message).toBe(
    (single.plates[2] as { error: { message: string } }).error.message,
  );
  expect(three.plates[2]).toEqual(single.plates[2]);
  expect(three.plates[1]).toEqual(one.plates[1]);
  expect(three.helperWorkers).toBeGreaterThan(0);
});
