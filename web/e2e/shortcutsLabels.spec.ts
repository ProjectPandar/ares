import { expect, type Page } from "@playwright/test";
import { fileURLToPath } from "node:url";
import { test } from "./failureDiagnostics";
import { shownTab } from "./shownTab";

const fixture = (path: string) => fileURLToPath(new URL(`../../tests/parity/${path}`, import.meta.url));
const viewport = (page: Page) => shownTab(page).getByTestId("viewport");
const instances = async (page: Page) =>
  JSON.parse((await shownTab(page).locator(".viewport").getAttribute("data-instances"))!);

async function ready(page: Page) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
}

test("registry labels update tooltips and the remaining existing-action keys drive the browser", async ({ page }) => {
  await ready(page);
  await page.getByTestId("import-input").setInputFiles(fixture("cube10.stl"));
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  const row = page.getByTestId("object-list").getByRole("treeitem").nth(1);
  await row.click();

  // Menu/tooltip labels come from the registry, so a rebind is visible at once.
  await page.keyboard.press("?");
  await page
    .getByRole("dialog", { name: "Keyboard Shortcuts" })
    .getByRole("tab", { name: "Prepare", exact: true })
    .click();
  const orientRow = page.locator('[data-shortcut="Orient"]');
  await orientRow.getByRole("button", { name: "Edit Auto orient all/selected objects" }).click();
  await page.keyboard.press("z");
  await page
    .getByRole("dialog", { name: "Auto orient all/selected objects", exact: true })
    .getByRole("button", { name: "OK", exact: true })
    .click();
  await page.keyboard.press("Escape");
  await expect(
    page.getByRole("toolbar", { name: "Main toolbar" }).getByRole("button", { name: "Auto orient" }),
  ).toHaveAttribute(
    "title",
    "Auto orient all/selected objects [Z]\nAuto orient all objects on current plate [Shift+Q]",
  );

  // N: Color Painting gizmo; D: Auto Drop toggle.
  await page.keyboard.press("n");
  await expect
    .poll(async () => JSON.parse((await viewport(page).getAttribute("data-gizmo"))!).mode)
    .toBe("mmuSegmentation");
  await page.keyboard.press("n");
  await page.keyboard.press("Escape");
  await row.click();
  expect((await instances(page)).probe.objects[0].instances[0].auto_drop).toBe(true);
  await page.keyboard.press("d");
  await expect.poll(async () => (await instances(page)).probe.objects[0].instances[0].auto_drop).toBe(false);
  await page.keyboard.press("d");
  await expect.poll(async () => (await instances(page)).probe.objects[0].instances[0].auto_drop).toBe(true);

  // Ctrl+7: current plate view (topfront around the plate centre, without Ctrl+0's bed zoom).
  await page.keyboard.press("Control+3");
  await expect(page.getByTestId("view-toolbar").getByRole("button", { name: "Front", pressed: true })).toBeVisible();
  await page.keyboard.press("Control+7");
  await expect(page.getByTestId("view-toolbar").locator("[aria-pressed=true]")).toHaveCount(0);
  const camera = JSON.parse((await viewport(page).getAttribute("data-camera"))!) as {
    position: number[];
    target: number[];
  };
  const offset = camera.position.map((value, index) => value - camera.target[index]);
  const length = Math.hypot(...offset);
  expect(offset[1] / length).toBeCloseTo(-Math.SQRT1_2, 2);
  expect(offset[2] / length).toBeCloseTo(Math.SQRT1_2, 2);
});

test("Ctrl+S and Ctrl+Shift+S save the project and Ctrl+Shift+G opens the print flow", async ({ page }) => {
  await ready(page);
  await page.getByTestId("import-input").setInputFiles(fixture("planar-cut/clone-single.3mf"));
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  for (const chord of ["Control+s", "Control+Shift+s"]) {
    const [download] = await Promise.all([page.waitForEvent("download"), page.keyboard.press(chord)]);
    expect(download.suggestedFilename()).toMatch(/\.3mf$/);
  }
  await page.keyboard.press("Control+r");
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 120_000 });
  await page.keyboard.press("Control+Shift+g");
  await expect(page.getByRole("dialog", { name: "Sign in to Pandar Cloud", exact: true })).toBeVisible();
});
