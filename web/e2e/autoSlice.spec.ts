import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { FIRST_RUN_CONFIG, test } from "./failureDiagnostics";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
const FIXTURE = "tests/parity/fix-model-info/non-round.3mf";

function seedAutoSlice(page: Page, enabled: boolean, delaySeconds: number) {
  return page.addInitScript(
    (config) => {
      localStorage.setItem("ares.config", JSON.stringify(config));
      const original = Worker.prototype.postMessage as unknown as (
        this: Worker,
        message: unknown,
        transfer?: Transferable[],
      ) => void;
      const windowWithCounter = window as unknown as { aresSliceRequests: number };
      windowWithCounter.aresSliceRequests = 0;
      Worker.prototype.postMessage = function (this: Worker, message: unknown, transfer?: Transferable[]) {
        const kind = (message as { kind?: string } | null)?.kind;
        if (
          kind === "sliceProject" ||
          kind === "sliceWithProfiles" ||
          kind === "platerSlice" ||
          kind === "platerSliceWithProfiles" ||
          kind === "sliceStl"
        )
          windowWithCounter.aresSliceRequests += 1;
        return original.call(this, message, transfer);
      } as typeof Worker.prototype.postMessage;
    },
    {
      ...FIRST_RUN_CONFIG,
      preferences: {
        ...FIRST_RUN_CONFIG.preferences,
        autoSliceAfterChange: enabled,
        autoSliceChangeDelaySeconds: delaySeconds,
      },
    },
  );
}

async function openPreview(page: Page, fixture = FIXTURE) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(`${repositoryRoot}${fixture}`);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await page.getByRole("link", { name: "Preview", exact: true }).click();
  await expect(page).toHaveURL(/\/preview$/);
}

async function setLayerHeight(page: Page, value: string) {
  const field = page.getByTestId("process-settings").getByRole("textbox", { name: "layer_height", exact: true });
  await expect(field).toBeVisible({ timeout: 30_000 });
  await field.fill(value);
  await field.press("Enter");
}

const sliceRequests = (page: Page) =>
  page.evaluate(() => (window as unknown as { aresSliceRequests: number }).aresSliceRequests);

async function exportGcode(page: Page) {
  const [download] = await Promise.all([
    page.waitForEvent("download", { timeout: 60_000 }),
    page.getByRole("navigation").getByRole("button", { name: "Export G-code file", exact: true }).click(),
  ]);
  const path = await download.path();
  return readFileSync(path!, "utf8");
}

test("the Control page exposes Auto slice after changes with its delay in seconds", async ({ page }) => {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.keyboard.press("Control+p");
  const dialog = page.getByRole("dialog", { name: "Preferences", exact: true });
  await dialog.getByRole("tab", { name: "Control", exact: true }).click();
  const checkbox = dialog.getByRole("checkbox", { name: "Auto slice after changes", exact: true });
  await expect(checkbox).not.toBeChecked();
  const delay = dialog.getByRole("textbox", { name: "Auto slice change delay in seconds", exact: true });
  await expect(dialog).not.toContainText("Delay in seconds before auto slicing starts");
  await expect(delay).toHaveAttribute(
    "title",
    "Delay in seconds before auto slicing starts, allowing multiple edits to be grouped. Use 0 to slice immediately.",
  );
  await expect(delay).toHaveValue("1");
  await expect(delay).toBeDisabled();
  await checkbox.check();
  await expect(delay).toBeEnabled();
  await delay.fill("0");
  await delay.press("Enter");
  await delay.blur();
  const stored = await page.evaluate(() => JSON.parse(localStorage.getItem("ares.config") ?? "null").preferences);
  expect(stored).toMatchObject({ autoSliceAfterChange: true, autoSliceChangeDelaySeconds: 0 });
});

test("a setting change in Preview starts a slice after the delay without pressing Slice", async ({ page }) => {
  test.setTimeout(300_000);
  await seedAutoSlice(page, true, 1);
  await openPreview(page);
  await setLayerHeight(page, "0.12");
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 120_000 });
  expect(await sliceRequests(page)).toBe(1);
  const gcode = await exportGcode(page);
  expect(gcode).toMatch(/^; layer_height = 0\.12$/m);
});

test("several quick edits with a delay start one slice with the last value", async ({ page }) => {
  test.setTimeout(300_000);
  await seedAutoSlice(page, true, 1);
  await openPreview(page);
  await setLayerHeight(page, "0.21");
  await setLayerHeight(page, "0.22");
  await setLayerHeight(page, "0.23");
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 120_000 });
  expect(await sliceRequests(page)).toBe(1);
  const gcode = await exportGcode(page);
  expect(gcode).toMatch(/^; layer_height = 0\.23$/m);
});

test("a zero delay slices as soon as the setting changes", async ({ page }) => {
  test.setTimeout(300_000);
  await seedAutoSlice(page, true, 0);
  await openPreview(page);
  await setLayerHeight(page, "0.11");
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 120_000 });
  expect(await sliceRequests(page)).toBe(1);
  const gcode = await exportGcode(page);
  expect(gcode).toMatch(/^; layer_height = 0\.11$/m);
});

test("choosing plate 2 in Preview starts no slice, and the next edit slices the shown plate", async ({ page }) => {
  test.setTimeout(300_000);
  await seedAutoSlice(page, true, 0);
  await openPreview(page, "tests/parity/custom-gcode-overview/two-plates.3mf");
  const plate2 = page.getByRole("navigation", { name: "Plates" }).getByRole("button", { name: "Plate 2", exact: true });
  await plate2.click();
  await expect(plate2).toHaveAttribute("aria-current", "true");
  expect(await sliceRequests(page)).toBe(0);
  await setLayerHeight(page, "0.12");
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 120_000 });
  expect(await sliceRequests(page)).toBe(1);
  await expect(plate2).toHaveAttribute("aria-current", "true");
});

test("an unprintable object on the shown plate starts no auto slice", async ({ page }) => {
  test.setTimeout(300_000);
  await seedAutoSlice(page, true, 0);
  await openPreview(page);
  const row = page
    .getByTestId("object-list")
    .getByRole("treeitem")
    .filter({ hasNotText: /^Plate/ })
    .first();
  await row.click({ button: "right" });
  await page
    .getByRole("menu", { name: "Object menu" })
    .getByRole("menuitemcheckbox", { name: /Printable/ })
    .click();
  await expect(page.locator(".object-row.unprintable")).toHaveCount(1);
  await setLayerHeight(page, "0.11");
  await row.click({ button: "right" });
  await page
    .getByRole("menu", { name: "Object menu" })
    .getByRole("menuitemcheckbox", { name: /Printable/ })
    .click();
  await expect(page.locator(".object-row.unprintable")).toHaveCount(0);
  await setLayerHeight(page, "0.13");
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 120_000 });
  expect(await sliceRequests(page)).toBe(1);
});
