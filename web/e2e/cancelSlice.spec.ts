import { heldReplies, holdReplies, installReplyHold, releaseReplies } from "./replyHold";
import { execFileSync } from "node:child_process";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { loadVendor } from "@ares-slicer/profiles";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { FIRST_RUN_CONFIG, test } from "./failureDiagnostics";
import { normalize } from "./orcaGcode";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
const artifacts = fileURLToPath(new URL("../../target/web-e2e/cancel-slice/", import.meta.url));
const fixture = `${repositoryRoot}web/e2e/fixtures/sliceAll/four-plates.3mf`;

function seedCancel(page: Page) {
  return page.addInitScript(
    (config) => {
      localStorage.setItem("ares.config", JSON.stringify(config));
      const starts: number[] = [];
      (window as unknown as { sliceStarts: number[] }).sliceStarts = starts;
      const original = Worker.prototype.postMessage as unknown as (
        this: Worker,
        message: unknown,
        transfer?: Transferable[],
      ) => void;
      Worker.prototype.postMessage = function (this: Worker, message: unknown, transfer?: Transferable[]) {
        const kind = (message as { kind?: string } | null)?.kind;
        if (
          kind === "sliceProject" ||
          kind === "sliceWithProfiles" ||
          kind === "platerSlice" ||
          kind === "platerSliceWithProfiles" ||
          kind === "platerSliceWithProfilesHandOver" ||
          kind === "sliceStl"
        )
          starts.push(performance.now());
        return original.call(this, message, transfer);
      } as typeof Worker.prototype.postMessage;
    },
    {
      ...FIRST_RUN_CONFIG,
      preferences: { ...FIRST_RUN_CONFIG.preferences, autoSliceAfterChange: true, autoSliceChangeDelaySeconds: 0 },
    },
  );
}

async function exportGcode(page: Page) {
  const [download] = await Promise.all([
    page.waitForEvent("download", { timeout: 60_000 }),
    page.getByRole("navigation").getByRole("button", { name: "Export G-code file", exact: true }).click(),
  ]);
  return readFileSync((await download.path())!, "utf8");
}

test("a setting change during a slice cancels it quickly and the next result matches the command line", async ({
  page,
}) => {
  test.setTimeout(300_000);
  mkdirSync(artifacts, { recursive: true });
  await seedCancel(page);
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(fixture);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 120_000 });
  await page.getByRole("link", { name: "Preview", exact: true }).click();
  const plates = page.getByRole("navigation", { name: "Plates" });
  await plates.getByRole("button", { name: "Plate 2", exact: true }).click();
  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slicing plate", { timeout: 30_000 });
  const field = page.getByTestId("process-settings").getByRole("textbox", { name: "layer_height", exact: true });
  await expect(field).toBeVisible({ timeout: 30_000 });
  await page.evaluate(() => {
    (window as unknown as { changedAt: number }).changedAt = performance.now();
  });
  await field.fill("0.12");
  await field.press("Enter");
  await page.waitForFunction(() => (window as unknown as { sliceStarts: number[] }).sliceStarts.length >= 2, {
    timeout: 10_000,
  });
  const timing = await page.evaluate(() => {
    const { sliceStarts, changedAt } = window as unknown as { sliceStarts: number[]; changedAt: number };
    return { gapMs: sliceStarts[1]! - changedAt, starts: sliceStarts.length };
  });
  console.log("CANCEL_GAP", JSON.stringify(timing));
  expect(timing.gapMs).toBeLessThan(2000);
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 120_000 });
  const browser = normalize(await exportGcode(page), "Ares");
  expect(browser).toMatch(/^; layer_height = 0\.12$/m);
  const catalog = `${artifacts}custom-catalog.json`;
  writeFileSync(
    catalog,
    JSON.stringify({ vendors: await Promise.all(["OrcaFilamentLibrary", "Custom"].map(loadVendor)), imports: [] }),
  );
  const nativePath = `${artifacts}plate2.gcode`;
  execFileSync(`${repositoryRoot}target/release/ares`, [
    "slice",
    "--project-preset-catalog",
    catalog,
    "--plate",
    "2",
    "--overrides",
    JSON.stringify({ layer_height: "0.12", curr_bed_type: "High Temp Plate" }),
    "-o",
    nativePath,
    fixture,
  ]);
  const native = normalize(readFileSync(nativePath, "utf8"), "Ares");
  const executable = (gcode: string) => {
    const at = gcode.indexOf("; EXECUTABLE_BLOCK_START");
    expect(at).toBeGreaterThan(0);
    return gcode.slice(at);
  };
  expect(executable(browser)).toBe(executable(native));
});

const starts = (page: import("@playwright/test").Page) =>
  page.evaluate(() => (window as unknown as { sliceStarts: number[] }).sliceStarts.length);
const cancelPanel = (page: import("@playwright/test").Page) =>
  page.getByRole("region", { name: "Slicing progress", exact: true });
const cubeFile = fileURLToPath(new URL("../../tests/parity/cube10.stl", import.meta.url));
const smallPlates = fileURLToPath(new URL("./fixtures/sliceAll/small-plates.3mf", import.meta.url));

test("Cancel starts no slice by itself and the next change does", async ({ page }) => {
  test.setTimeout(180_000);
  await seedCancel(page);
  await page.addInitScript(installReplyHold, "platerSliceWithProfiles");
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(cubeFile);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await page.getByRole("link", { name: "Preview", exact: true }).click();
  const panel = cancelPanel(page);
  await holdReplies(page);
  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect.poll(() => heldReplies(page)).toBe(1);
  await panel.getByRole("button", { name: "Cancel", exact: true }).click();
  await releaseReplies(page);
  await expect(panel.getByText("Slicing Canceled", { exact: true })).toBeVisible();
  await expect(panel).toHaveCount(0, { timeout: 6_000 });
  expect(await starts(page)).toBe(1);
  const field = page.getByTestId("process-settings").getByRole("textbox", { name: "layer_height", exact: true });
  await field.fill("0.24");
  await field.press("Enter");
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 120_000 });
  expect(await starts(page)).toBe(2);
});

test("Cancel ends both engines of Slice all and nothing more starts", async ({ page }) => {
  test.setTimeout(240_000);
  await page.addInitScript(() =>
    Object.defineProperty(navigator, "hardwareConcurrency", { configurable: true, get: () => 4 }),
  );
  await seedCancel(page);
  await page.addInitScript(installReplyHold, ["platerSliceWithProfiles", "platerSliceWithProfilesHandOver"]);
  const engines = new Set<unknown>();
  page.on("worker", (worker) => {
    engines.add(worker);
    worker.on("close", () => engines.delete(worker));
  });
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(smallPlates);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  const panel = cancelPanel(page);
  const nav = page.getByRole("navigation");
  await nav.getByRole("button", { name: "Slicing options", exact: true }).click();
  await page.getByRole("menuitemradio", { name: "Slice all", exact: true }).click();
  const before = engines.size;
  await holdReplies(page);
  await nav.getByRole("button", { name: "Slice all", exact: true }).click();
  await expect.poll(() => heldReplies(page), { timeout: 60_000 }).toBe(2);
  expect(engines.size).toBe(before + 1);
  await panel.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect.poll(() => engines.size).toBe(before);
  await releaseReplies(page);
  await expect(panel.getByText("Slicing Canceled", { exact: true })).toBeVisible();
  await expect(panel).toHaveCount(0, { timeout: 6_000 });
  expect(await starts(page)).toBe(2);
  await nav.getByRole("button", { name: "Slice all", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 120_000 });
  expect(await starts(page)).toBe(6);
});
