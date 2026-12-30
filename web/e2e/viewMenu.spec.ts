import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { importAppFixture, openApp, uiProbe } from "./platerOpsOracle";
import { fixture, fitObjects, poll, viewport } from "./measureFixture";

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
  const labels = [
    "3D Navigator",
    "Zoom button",
    "Overhangs",
    "Outline",
    "Wireframe",
    "X-Ray",
    "Axes",
    "Gridlines",
    "Focus mode",
    "Labels",
    "Center of mass",
  ];
  for (const label of labels) await expect(menu.getByRole("menuitemcheckbox", { name: label })).toBeVisible();
  const item = (label: string) => menu.getByRole("menuitemcheckbox", { name: label });
  // Defaults from GUI_App/Plater: navigator on, zoom on, overhang off, outline off, wireframe off, xray off, axes off, gridlines on, focus off, labels on, center of mass off.
  const defaults: [string, string][] = [
    ["3D Navigator", "true"],
    ["Zoom button", "true"],
    ["Overhangs", "false"],
    ["Outline", "false"],
    ["Wireframe", "false"],
    ["X-Ray", "false"],
    ["Axes", "false"],
    ["Gridlines", "true"],
    ["Focus mode", "false"],
    ["Labels", "true"],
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
  await item("Wireframe").click();
  await expect(viewport(page)).toHaveAttribute("data-wireframe", "true");
  await item("Wireframe").click();
  await expect(viewport(page)).toHaveAttribute("data-wireframe", "false");
});
