import { fileURLToPath } from "node:url";
import { expect } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { enterAssembly, tree } from "./assemblyPage";

const GAP = fileURLToPath(new URL("../../tests/parity/mixed-filament-runtime/multi-gap-control.3mf", import.meta.url));
const CUBE = fileURLToPath(new URL("../../tests/parity/cube10.stl", import.meta.url));
const info = (page: import("@playwright/test").Page) => page.getByRole("region", { name: "Assembly Info" });

test("Assembly Info shows the selected part size and volume and follows the explosion ratio", async ({ page }) => {
  test.setTimeout(180_000);
  await enterAssembly(page, CUBE);
  await page.keyboard.press("Escape");
  await expect(info(page)).toHaveCount(0);
  await tree(page).locator("[data-object-id]").first().click();
  await expect(info(page)).toBeVisible();
  await expect(info(page)).toContainText("Volume:");
  await expect(info(page)).toContainText("1000.00");
  await expect(info(page)).toContainText("Size:");
  await expect(info(page)).toContainText("10.00 x 10.00 x 10.00");
  await page.keyboard.press("Escape");
  await expect(info(page)).toHaveCount(0);

  // OrcaSlicer 2.5.5 window, multi-gap-control.3mf, Object 1 selected:
  // ratio 1.00 -> Volume 600.00, Size 10.00 x 10.00 x 6.00 (c3-ref-0102);
  // ratio 2.00 -> Volume 680.00, Size 10.00 x 10.00 x 6.80 (c3-ref4).
  await enterAssembly(page, GAP);
  await tree(page).locator('[data-object-id="10"]').click();
  await expect(info(page)).toContainText("600.00");
  await expect(info(page)).toContainText("10.00 x 10.00 x 6.00");
  const ratio = page.getByRole("spinbutton", { name: "Explosion Ratio", exact: true });
  await ratio.fill("2");
  await ratio.press("Enter");
  await expect(info(page)).toContainText("680.00");
  await expect(info(page)).toContainText("10.00 x 10.00 x 6.80");
  await page.keyboard.press("n");
  await expect(page.getByRole("heading", { name: "Color Painting", exact: true })).toBeVisible();
  await expect(info(page)).toBeVisible();
  await expect(info(page)).toContainText("680.00");
});
