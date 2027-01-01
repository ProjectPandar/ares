import { mkdirSync, rmSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { prismProject } from "./prismProject";
import { shownTab } from "./shownTab";

const artifacts = fileURLToPath(new URL("../../target/web-e2e/auto-orient/", import.meta.url));
const tiltedPrism = "1 0 0 0 0.8660254 -0.5 0 0.5 0.8660254 100 100 0";

type Probe = { objects: { instances: { matrix: number[] }[] }[] };

const matrices = async (page: Page) =>
  (JSON.parse((await shownTab(page).locator(".viewport").getAttribute("data-instances"))!) as Probe).objects.map(
    ({ instances }) => instances.map(({ matrix }) => matrix),
  );

async function openTiltedPrism(page: Page) {
  const project = `${artifacts}tilted-prism.3mf`;
  writeFileSync(project, prismProject(tiltedPrism));
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByTestId("import-input").setInputFiles(project);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
}

test("Auto Orient enables the toolbar and Q/Shift+Q each make one undoable action", async ({ page }) => {
  test.setTimeout(180_000);
  rmSync(artifacts, { recursive: true, force: true });
  mkdirSync(artifacts, { recursive: true });
  await openTiltedPrism(page);

  const autoOrient = page.getByRole("toolbar", { name: "Main toolbar" }).getByRole("button", {
    name: "Auto orient",
    exact: true,
  });
  await expect(autoOrient).toBeEnabled();
  await expect(autoOrient).toHaveAttribute(
    "title",
    "Auto orient all/selected objects [Q]\nAuto orient all objects on current plate [Shift+Q]",
  );

  const before = await matrices(page);
  await page.keyboard.press("q");
  await expect.poll(() => matrices(page)).not.toEqual(before);
  await page.keyboard.press("ControlOrMeta+z");
  await expect.poll(() => matrices(page)).toEqual(before);
  await page.keyboard.press("ControlOrMeta+z");
  await expect.poll(() => matrices(page)).toEqual(before);

  await page.keyboard.press("Shift+q");
  await expect.poll(() => matrices(page)).not.toEqual(before);
  await page.keyboard.press("ControlOrMeta+z");
  await expect.poll(() => matrices(page)).toEqual(before);
});

// The selected-object fallback is distinct from Lay on Face's single-full-instance rule.
test("Auto Orient remains available for a selected object without changing the source scope", async ({ page }) => {
  test.setTimeout(180_000);
  rmSync(artifacts, { recursive: true, force: true });
  mkdirSync(artifacts, { recursive: true });
  await openTiltedPrism(page);
  const object = page.getByTestId("object-list").getByRole("treeitem").nth(1);
  await object.click();
  await expect(object).toHaveAttribute("aria-selected", "true");
  await expect(
    page.getByRole("toolbar", { name: "Main toolbar" }).getByRole("button", { name: "Auto orient", exact: true }),
  ).toBeEnabled();
});

test("Auto Orient reports locked current plate and locked selection notices", async ({ page }) => {
  test.setTimeout(180_000);
  rmSync(artifacts, { recursive: true, force: true });
  mkdirSync(artifacts, { recursive: true });
  await openTiltedPrism(page);
  await page.getByRole("button", { name: "Lock plate 1" }).click();
  const before = await matrices(page);
  await page.keyboard.press("Shift+q");
  const notice = page.getByTestId("plate-info-notice");
  await expect(notice).toContainText("This plate is locked.\nCannot auto-orient on this plate.");
  expect(await matrices(page)).toEqual(before);
  const object = page.getByTestId("object-list").getByRole("treeitem").nth(1);
  await object.click();
  await page.keyboard.press("q");
  await expect(notice).toContainText(
    "All the selected objects are on a locked plate.\nCannot auto-orient these objects.",
  );
  expect(await matrices(page)).toEqual(before);
});
