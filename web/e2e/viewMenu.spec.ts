import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { importAppFixture, openApp, uiProbe } from "./platerOpsOracle";
import { fixture, fitObjects, poll } from "./measureFixture";

async function openMenu(page: Page) {
  await page.getByRole("toolbar", { name: "Canvas toolbar" }).getByRole("button", { name: "View menu" }).click();
  return page.getByRole("menu", { name: "View menu" });
}

test("View menu rows toggle the viewport state", async ({ page }) => {
  test.setTimeout(300_000);
  await openApp(page);
  await importAppFixture(page, "section-pixels.3mf", new Uint8Array(fixture()));
  await poll(async () => (await uiProbe(page)).objects.length).toBe(2);
  await fitObjects(page);
  const menu = await openMenu(page);
  const labels = ["3D Navigator", "Zoom button", "Axes", "Gridlines", "Focus mode", "Center of mass"];
  for (const label of labels) await expect(menu.getByRole("menuitemcheckbox", { name: label })).toBeVisible();
  const item = (label: string) => menu.getByRole("menuitemcheckbox", { name: label });
  // AppConfig.cpp:416-425 defaults: axes true, labels false, overhang false; GUI_App navigator/zoom/gridlines true.
  const defaults: [string, string][] = [
    ["3D Navigator", "true"],
    ["Zoom button", "true"],
    ["Axes", "true"],
    ["Gridlines", "true"],
    ["Focus mode", "false"],
    ["Center of mass", "false"],
  ];
  for (const [label, checked] of defaults) await expect(item(label)).toHaveAttribute("aria-checked", checked);
  for (const [label, checked] of defaults) {
    await item(label).click();
    await expect(item(label)).toHaveAttribute("aria-checked", checked === "true" ? "false" : "true");
    await item(label).click();
    await expect(item(label)).toHaveAttribute("aria-checked", checked);
  }
  await item("3D Navigator").click();
  await expect(page.locator(".view-cube")).toHaveCount(0);
  await item("3D Navigator").click();
  await expect(page.locator(".view-cube")).toHaveCount(2);
});
