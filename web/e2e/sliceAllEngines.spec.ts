import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Download, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { shownTab } from "./shownTab";
import { canvasDigest } from "./toolpathPreview";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
const artifacts = fileURLToPath(new URL("../../target/web-e2e/slice-all-engines/", import.meta.url));
const fixture = `${repositoryRoot}web/e2e/fixtures/sliceAll/four-plates.3mf`;
const errorFixture = `${repositoryRoot}web/e2e/fixtures/sliceAll/four-plates-error.3mf`;
const action = (page: Page, name: string) => page.getByRole("navigation").getByRole("button", { name, exact: true });
const thumb = (page: Page, id: number) =>
  page.getByRole("navigation", { name: "Plates" }).getByRole("button", { name: `Plate ${id}`, exact: true });
const status = (page: Page) => page.getByTestId("status");

async function setCores(page: Page, cores: number) {
  await page.addInitScript((value) => {
    Object.defineProperty(navigator, "hardwareConcurrency", { configurable: true, get: () => value });
  }, cores);
}

async function openProject(page: Page, path: string) {
  if (page.url().startsWith("http")) await page.evaluate(() => localStorage.removeItem("ares.config"));
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(path);
  await expect(status(page)).toHaveText("Ready to slice", { timeout: 120_000 });
}

function watchWorkers(page: Page) {
  const created: number[] = [];
  const listener = () => {
    created.push(1);
  };
  page.on("worker", listener);
  return {
    created,
    stop: () => page.off("worker", listener),
  };
}

async function sliceAllFromPreview(page: Page) {
  await page.getByRole("link", { name: "Preview", exact: true }).click();
  await page.getByTestId("all-plates-stats-button").click();
}

async function downloadBytes(download: Download) {
  return readFileSync((await download.path())!);
}

async function exportAllPlateSlicedFile(page: Page) {
  const file = page.getByRole("button", { name: "File", exact: true });
  const menu = page.getByRole("menu", { name: "File", exact: true });
  const [download] = await Promise.all([
    page.waitForEvent("download"),
    (async () => {
      await file.click();
      await menu.getByRole("menuitem", { name: "Export", exact: true }).hover();
      await page
        .getByRole("menu", { name: "Export", exact: true })
        .getByRole("menuitem", { name: "Export all plate sliced file...", exact: true })
        .click();
    })(),
  ]);
  return downloadBytes(download);
}

async function exportGcode(page: Page) {
  const [download] = await Promise.all([page.waitForEvent("download"), action(page, "Export G-code file").click()]);
  return downloadBytes(download);
}

async function collectAllPlates(page: Page) {
  console.log("COLLECT start");
  await expect(status(page)).toContainText("Slice complete", { timeout: 900_000 });
  console.log("COLLECT complete seen");
  await expect(page.getByRole("slider", { name: "Moves" })).toBeVisible({ timeout: 60_000 });
  const stats = await page.getByRole("dialog", { name: "Statistics of All Plates" }).innerText({ timeout: 30_000 });
  console.log("COLLECT stats");
  const gcodes: Buffer[] = [];
  const summaries: string[] = [];
  const previews: string[] = [];
  for (const id of [1, 2, 3, 4]) {
    console.log("COLLECT plate", id);
    await thumb(page, id).click();
    await expect(page.getByTestId("slice-plate")).toHaveText(String(id), { timeout: 60_000 });
    await expect(page.getByRole("slider", { name: "Moves" })).toBeVisible({ timeout: 60_000 });
    const summary = (await page.getByTestId("slice-summary").innerText()).replace(
      /Slicing time\s*\n?\s*[\d.]+ s/,
      "Slicing time\n— s",
    );
    summaries.push(summary);
    previews.push(await canvasDigest(page));
    gcodes.push(await exportGcode(page));
  }
  console.log("COLLECT export all sliced");
  const allSliced = await exportAllPlateSlicedFile(page);
  console.log("COLLECT done");
  return { stats, gcodes, summaries, previews, allSliced };
}

test("one and four engines give the same G-code, statistics, previews and all-plate sliced export", async ({
  page,
}) => {
  test.setTimeout(1_500_000);
  mkdirSync(artifacts, { recursive: true });
  await setCores(page, 2);
  await openProject(page, fixture);
  let workers = watchWorkers(page);
  console.log("ONE start");
  const oneStarted = Date.now();
  await sliceAllFromPreview(page);
  await expect(status(page)).toContainText("Slice complete", { timeout: 900_000 });
  const oneSeconds = (Date.now() - oneStarted) / 1000;
  console.log("ONE complete", oneSeconds);
  workers.stop();
  const oneCreated = workers.created.length;
  const one = await collectAllPlates(page);

  await setCores(page, 8);
  await openProject(page, fixture);
  workers = watchWorkers(page);
  console.log("FOUR start");
  const fourStarted = Date.now();
  await sliceAllFromPreview(page);
  await expect(status(page)).toContainText("Slice complete", { timeout: 900_000 });
  const fourSeconds = (Date.now() - fourStarted) / 1000;
  console.log("FOUR complete", fourSeconds);
  workers.stop();
  const fourCreated = workers.created.length;
  const four = await collectAllPlates(page);

  expect(oneCreated, "one engine starts no helper").toBe(0);
  expect(fourCreated, "four engines start helpers").toBeGreaterThan(0);
  expect(four.stats).toBe(one.stats);
  for (let i = 0; i < 4; i++) {
    expect(four.gcodes[i].equals(one.gcodes[i]), `plate ${i + 1} G-code`).toBe(true);
    expect(four.summaries[i], `plate ${i + 1} statistics`).toBe(one.summaries[i]);
    expect(four.previews[i], `plate ${i + 1} preview picture`).toBe(one.previews[i]);
  }
  expect(four.allSliced.equals(one.allSliced), "Export all plate sliced file").toBe(true);
  writeFileSync(
    `${artifacts}equivalence.json`,
    `${JSON.stringify({ oneSeconds, fourSeconds, oneCreated, fourCreated }, null, 2)}\n`,
  );
  console.log("SLICE_ALL_SECONDS", JSON.stringify({ oneSeconds, fourSeconds }));
});

test("Slice all ends on the last plate and the shown plate only moves forward", async ({ page }) => {
  test.setTimeout(900_000);
  await setCores(page, 8);
  const workers = watchWorkers(page);
  await openProject(page, fixture);
  await page.getByRole("link", { name: "Preview", exact: true }).click();
  await page.evaluate(() => {
    const samples: { shown: number; label: string; current: number | null }[] = [];
    (window as unknown as { shownSamples: typeof samples }).shownSamples = samples;
    let last = "";
    const timer = setInterval(() => {
      const label = document.querySelector("[data-testid=all-plates-stats-button] span")?.textContent ?? "";
      const viewport = document.querySelector(".tab-pane:not([hidden]) [data-testid=viewport]");
      const raw = viewport?.getAttribute("data-plates");
      const current = raw ? (JSON.parse(raw) as { current: number }).current : null;
      const match = label.match(/^Slicing: (\d+)/);
      const key = `${label}|${current}`;
      if (!match || key === last) return;
      last = key;
      samples.push({ shown: Number(match[1]) - 1, label, current });
    }, 25);
    (window as unknown as { stopShownSamples: () => void }).stopShownSamples = () => clearInterval(timer);
  });
  await page.getByTestId("all-plates-stats-button").click();
  await expect(status(page)).toContainText("Slice complete", { timeout: 900_000 });
  const samples = await page.evaluate(() => {
    (window as unknown as { stopShownSamples: () => void }).stopShownSamples();
    return (window as unknown as { shownSamples: { shown: number; label: string; current: number | null }[] })
      .shownSamples;
  });
  workers.stop();
  expect(workers.created.length).toBeGreaterThan(0);
  expect(samples.length).toBeGreaterThan(1);
  const shown = samples.map((sample) => sample.shown);
  expect(shown[0]).toBe(0);
  for (let i = 1; i < shown.length; i++) expect(shown[i], `shown plate at ${i}`).toBeGreaterThanOrEqual(shown[i - 1]);
  await expect(page.getByTestId("slice-plate")).toHaveText("4", { timeout: 60_000 });
  await expect(page.getByRole("slider", { name: "Moves" })).toBeVisible({ timeout: 60_000 });
  await expect(shownTab(page).getByTestId("viewport").locator("canvas")).toBeVisible();
});

test("moving an object during Slice all stops it and the next Slice all works", async ({ page }) => {
  test.setTimeout(900_000);
  await setCores(page, 8);
  const workers = watchWorkers(page);
  await openProject(page, fixture);
  await sliceAllFromPreview(page);
  await expect(status(page)).toContainText(/Slicing plate/);
  await page.getByRole("link", { name: "Prepare", exact: true }).click();
  await page.getByTestId("object-list").getByRole("treeitem").filter({ hasText: "cube10" }).first().click();
  const positionX = page.getByRole("textbox", { name: "Position X", exact: true });
  const before = await positionX.inputValue();
  const canvas = shownTab(page).getByTestId("viewport").locator("canvas");
  const box = (await canvas.boundingBox())!;
  const [x, y] = [box.x + box.width / 2, box.y + box.height / 2];
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x + 80, y, { steps: 5 });
  await page.mouse.up();
  await expect.poll(() => positionX.inputValue(), { timeout: 120_000 }).not.toBe(before);
  await expect(status(page)).toHaveText("Ready to slice", { timeout: 120_000 });
  await page.waitForTimeout(1500);
  await expect(status(page)).toHaveText("Ready to slice");
  await expect(page.getByTestId("slice-plate")).toHaveCount(0);
  workers.stop();
  expect(workers.created.length).toBeGreaterThan(0);
  await page.getByRole("link", { name: "Preview", exact: true }).click();
  for (const id of [1, 2, 3, 4]) await expect(thumb(page, id)).toContainText("Not sliced");
  await sliceAllFromPreview(page);
  await expect(status(page)).toContainText("Slice complete", { timeout: 900_000 });
  await expect(page.getByTestId("slice-plate")).toHaveText("4", { timeout: 60_000 });
});

test("one failing plate keeps its error at that plate while the other plates slice", async ({ page }) => {
  test.setTimeout(900_000);
  await setCores(page, 8);
  const workers = watchWorkers(page);
  await openProject(page, errorFixture);
  await sliceAllFromPreview(page);
  await expect(status(page)).toContainText("Slice complete", { timeout: 900_000 });
  await expect(page.getByRole("slider", { name: "Moves" })).toBeVisible({ timeout: 60_000 });
  await thumb(page, 2).click();
  await expect(status(page)).toContainText("Slicing failed:", { timeout: 60_000 });
  const error = await status(page).innerText();
  expect(error.length).toBeGreaterThan("Slicing failed:".length);
  for (const id of [1, 3, 4]) {
    await thumb(page, id).click();
    await expect(page.getByTestId("slice-plate")).toHaveText(String(id), { timeout: 60_000 });
    await expect(status(page)).toContainText("Slice complete", { timeout: 60_000 });
    await expect(thumb(page, id)).not.toContainText("Not sliced");
  }
  workers.stop();
  expect(workers.created.length).toBeGreaterThan(0);
});

test.describe("phone", () => {
  test.use({ hasTouch: true, viewport: { width: 390, height: 844 } });

  test("phone project slices with exactly one worker", async ({ page }) => {
    test.setTimeout(900_000);
    await setCores(page, 8);
    await openProject(page, fixture);
    expect(await page.evaluate(() => navigator.maxTouchPoints)).toBeGreaterThan(0);
    const baselineWorkers = page.workers().length;
    const slicingWorkers = watchWorkers(page);
    await sliceAllFromPreview(page);
    await expect(status(page)).toContainText("Slice complete", { timeout: 900_000 });
    slicingWorkers.stop();
    expect(slicingWorkers.created, "no helper worker on a touch device").toEqual([]);
    expect(page.workers().length).toBe(baselineWorkers);
  });
});
