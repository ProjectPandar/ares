import { fileURLToPath } from "node:url";
import { expect } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { openProject } from "./mixedFilamentProject";

const MULTI = fileURLToPath(
  new URL("../../tests/parity/mixed-filament-runtime/multi-gap-control.3mf", import.meta.url),
);

test("Object operations is the original table with X/Y/Z header and per-quantity rows", async ({ page }) => {
  test.setTimeout(240_000);
  await openProject(page, MULTI);
  await page.getByTestId("object-list").locator("[data-object-id]").first().click();
  const panel = page.locator(".side-section").filter({ hasText: "Object operations" });
  await expect(panel).toBeVisible();
  for (const name of ["X", "Y", "Z"]) await expect(page.getByRole("columnheader", { name, exact: true })).toBeVisible();
  for (const name of ["Position", "Rotate (relative)", "Rotate (absolute)", "Scale", "Size"]) {
    const row = page.getByRole("rowheader", { name, exact: true });
    await expect(row).toBeVisible();
    const group = page.getByRole("group", { name, exact: true });
    await expect(group).toBeVisible();
  }
  await expect(page.getByRole("textbox", { name: "Position X", exact: true })).toBeVisible();
  await expect(page.getByRole("textbox", { name: "Size Z", exact: true })).toBeVisible();
  await expect(page.getByRole("checkbox", { name: "Uniform scale", exact: true })).toBeVisible();
});
