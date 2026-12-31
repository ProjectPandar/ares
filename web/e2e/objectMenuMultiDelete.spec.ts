import { fileURLToPath } from "node:url";
import { expect } from "@playwright/test";
import { test } from "./failureDiagnostics";

const root = fileURLToPath(new URL("../../", import.meta.url));
const FIXTURE = `${root}tests/parity/planar-cut/align-centerz-distributez-three-objects.3mf`;

test("several-objects Delete removes all selected objects and one undo restores them", async ({ page }) => {
  test.setTimeout(300_000);
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByTestId("import-input").setInputFiles(FIXTURE);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  const rows = page.getByTestId("object-list").getByRole("treeitem");
  await expect(rows).toHaveCount(4);
  await rows.nth(1).click();
  await page.keyboard.down("Control");
  await rows.nth(2).click();
  await rows.nth(3).click();
  await page.keyboard.up("Control");
  await rows.nth(1).click({ button: "right" });
  await page.getByRole("menu", { name: "Object menu" }).getByRole("menuitem", { name: "Delete", exact: true }).click();
  await expect(rows).toHaveCount(1);
  await page.keyboard.press("ControlOrMeta+z");
  await expect(rows).toHaveCount(4);
});
