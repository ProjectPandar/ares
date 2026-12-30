import { fileURLToPath } from "node:url";
import { expect } from "@playwright/test";
import { test } from "./failureDiagnostics";

const root = fileURLToPath(new URL("../../", import.meta.url));
const FIXTURE = `${root}tests/parity/custom-gcode-overview/two-plates.3mf`;

test("plate menu offers Arrange, Lock and Delete Plate in the source order", async ({ page }) => {
  test.setTimeout(300_000);
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByTestId("import-input").setInputFiles(FIXTURE);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  const tree = page.getByTestId("object-list");
  await expect(tree.getByRole("treeitem")).toHaveCount(4);
  await tree.getByRole("treeitem", { name: /^Plate 2\b/ }).click({ button: "right" });
  const menu = page.getByRole("menu", { name: "Plate menu" });
  await expect(menu).toBeVisible();
  for (const name of ["Arrange", "Lock", "Delete Plate"]) {
    await expect(menu.getByRole("menuitem", { name, exact: true })).toBeVisible();
  }
  await menu.getByRole("menuitem", { name: "Lock", exact: true }).click();
  await expect(
    tree.getByRole("treeitem", { name: /^Plate 2\b/ }).getByRole("button", { name: "Lock plate 2" }),
  ).toHaveAttribute("aria-pressed", "true");
  await tree.getByRole("treeitem", { name: /^Plate 2\b/ }).click({ button: "right" });
  await page
    .getByRole("menu", { name: "Plate menu" })
    .getByRole("menuitem", { name: "Delete Plate", exact: true })
    .click();
  await expect(tree.getByRole("treeitem", { name: /^Plate 2\b/ })).toHaveCount(0);
});
