import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { choose } from "./lhPresets";

const cube = fileURLToPath(new URL("../../tests/parity/cube10.stl", import.meta.url));
const preset = {
  type: "process",
  name: "painted-process",
  from: "user",
  instantiation: "true",
  version: "2.5.0.0",
  inherits: "0.20mm Standard @MyKlipper",
  enable_support: "1",
  support_type: "normal(auto)",
  support_threshold_angle: "35",
  fuzzy_skin: "external",
  enable_mixed_color_sublayer: "1",
};

const printer = {
  type: "machine",
  name: "painted-printer",
  from: "user",
  instantiation: "true",
  version: "2.5.0.0",
  inherits: "MyKlipper 0.4 nozzle",
  default_print_profile: "painted-process",
};

const cubeRow = (page: Page) =>
  page.getByTestId("object-list").getByRole("treeitem").filter({ hasText: "cube10" }).first();

async function openTool(page: Page, name: string) {
  await cubeRow(page).click();
  await page.getByRole("toolbar", { name: "Gizmos" }).getByRole("button", { name, exact: true }).click();
  const panel = page.getByRole("region", { name, exact: true });
  await expect(panel).toBeVisible();
  return panel;
}

// PresetBundle::prints.get_edited_preset() (GLGizmoFdmSupports.cpp, GLGizmoFuzzySkin.cpp, GUI_ObjectList.cpp:3461-3478).
test("painting tools and the height range question read the chosen process of a model file", async ({ page }) => {
  test.setTimeout(180_000);
  page.setDefaultTimeout(30_000);
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("preset-import-input").setInputFiles({
    name: "painted-process.json",
    mimeType: "application/json",
    buffer: Buffer.from(JSON.stringify(preset)),
  });
  await choose(page, "mouse", "Process preset", "User presets", "painted-process");
  await page.getByTestId("import-input").setInputFiles(cube);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });

  const support = await openTool(page, "Support Painting");
  await expect(support.getByText("35°", { exact: true })).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(support).toHaveCount(0);

  const fuzzy = await openTool(page, "Paint-on fuzzy skin");
  await expect(fuzzy.getByText(/Fuzzy skin is disabled/)).toHaveCount(0);
  await page.keyboard.press("Escape");
  await expect(fuzzy).toHaveCount(0);

  await cubeRow(page).click({ button: "right" });
  await page.getByRole("menuitem", { name: "Height Range Modifier", exact: true }).click();
  await expect(page.getByRole("dialog", { name: "Warning", exact: true })).toContainText("mixed color sublayer");
});

test("the tools read the process another printer brings while the object's settings are shown", async ({ page }) => {
  test.setTimeout(180_000);
  page.setDefaultTimeout(30_000);
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("preset-import-input").setInputFiles([
    {
      name: "painted-process.json",
      mimeType: "application/json",
      buffer: Buffer.from(JSON.stringify(preset)),
    },
    { name: "painted-printer.json", mimeType: "application/json", buffer: Buffer.from(JSON.stringify(printer)) },
  ]);
  await choose(page, "mouse", "Process preset", "User presets", "painted-process");
  await page.getByTestId("import-input").setInputFiles(cube);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await cubeRow(page).click();
  await page.getByRole("button", { name: "Object process settings", exact: true }).click();
  await choose(page, "mouse", "Printer preset", "User presets", "painted-printer");
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  const support = await openTool(page, "Support Painting");
  await expect(support.getByText("35°", { exact: true })).toBeVisible();
});
