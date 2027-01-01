import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect } from "@playwright/test";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { test } from "./failureDiagnostics";
import { enterAssembly, host, tree } from "./assemblyPage";

const GAP = fileURLToPath(new URL("../../tests/parity/mixed-filament-runtime/multi-gap-control.3mf", import.meta.url));
const CUBE = fileURLToPath(new URL("../../tests/parity/cube10.stl", import.meta.url));
const ONE_CUBE = fileURLToPath(new URL("../../tests/parity/plater-shading/one-cube.3mf", import.meta.url));
function rotatedProject(path: string) {
  const entries = unzipSync(readFileSync(ONE_CUBE));
  const config = strFromU8(entries["Metadata/model_settings.config"]!);
  entries["Metadata/model_settings.config"] = strToU8(
    config.replace(
      "</config>",
      '<assemble><assemble_item object_id="100" instance_id="0" transform="0.70710678 -0.70710678 0 0.70710678 0.70710678 0 0 0 1 110 110 4.9" offset="0 0 0" /></assemble></config>',
    ),
  );
  writeFileSync(path, zipSync(entries));
  return path;
}
const info = (page: import("@playwright/test").Page) => page.getByRole("region", { name: "Assembly Info" });

test("Assembly Info shows the selected part size and volume and follows the explosion ratio", async ({
  page,
}, infoTest) => {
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
  // get_bounding_box() is world-aligned (GLCanvas3D.cpp:11920-11927) even with Object coordinates.
  await page.getByRole("button", { name: "Return", exact: true }).click();
  await tree(page).locator("[data-object-id]").first().click();
  const rotate = page.getByRole("textbox", { name: "Rotate (relative) Z", exact: true });
  await rotate.fill("45");
  await rotate.press("Enter");
  await page.getByRole("combobox", { name: "Coordinate system" }).selectOption("object");
  await page.getByRole("button", { name: "Assembly View", exact: true }).click();
  await expect(host(page)).toHaveAttribute("data-assemble-view", "on");
  await tree(page).locator("[data-object-id]").first().click();
  // Turning in Prepare only changes the instance transformation (GLCanvas3D.cpp:5960-5965).
  await expect(info(page)).toContainText("1000.00");
  await expect(info(page)).toContainText("10.00 x 10.00 x 10.00");
  await page.keyboard.press("Escape");
  await expect(info(page)).toHaveCount(0);

  // A turned assemble_item shows the world box even with Object coordinates.
  await enterAssembly(page, rotatedProject(infoTest.outputPath("rotated-cube.3mf")));
  await tree(page).locator("[data-object-id]").first().click();
  await page.getByRole("combobox", { name: "Coordinate system" }).selectOption("object");
  await expect(info(page)).toContainText("2000.00");
  await expect(info(page)).toContainText("14.14 x 14.14 x 10.00");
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
