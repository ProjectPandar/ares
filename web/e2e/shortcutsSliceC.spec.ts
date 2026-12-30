import { expect, type Page } from "@playwright/test";
import { fileURLToPath } from "node:url";
import { test } from "./failureDiagnostics";

const fixture = (path: string) => fileURLToPath(new URL(`../../tests/parity/${path}`, import.meta.url));

async function loadCube(page: Page) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByTestId("import-input").setInputFiles(fixture("cube10.stl"));
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
}

const position = (page: Page, axis: "X" | "Y") => page.getByRole("textbox", { name: `Position ${axis}`, exact: true });

test("painting shortcuts select the active painter's existing tools", async ({ page }) => {
  await loadCube(page);
  await page.getByTestId("object-list").getByRole("treeitem").nth(1).click();
  await page.keyboard.press("l");
  const panel = page.locator(".support-painting");
  await expect(panel).toBeVisible();
  for (const [key, name] of [
    ["f", "Fill"],
    ["s", "Sphere"],
    ["c", "Circle"],
    ["g", "Gap Fill"],
  ] as const) {
    await page.keyboard.press(key);
    await expect(panel.getByRole("button", { name, exact: true })).toHaveAttribute("aria-pressed", "true");
  }
});

test("selection move and rotate shortcuts use world 10 mm, Shift 1 mm, Ctrl camera space and 45 degrees", async ({
  page,
}) => {
  await loadCube(page);
  const row = page.getByTestId("object-list").getByRole("treeitem").nth(1);
  await row.click();
  const x0 = Number(await position(page, "X").inputValue());
  const y0 = Number(await position(page, "Y").inputValue());

  await page.keyboard.press("ArrowRight");
  await expect.poll(async () => Number(await position(page, "X").inputValue())).toBeCloseTo(x0 + 10, 1);
  const x1 = Number(await position(page, "X").inputValue());
  await page.keyboard.press("Shift+ArrowLeft");
  await expect.poll(async () => Number(await position(page, "X").inputValue())).toBeCloseTo(x1 - 1, 1);

  await page.keyboard.press("Control+ArrowUp");
  await expect.poll(async () => Number(await position(page, "Y").inputValue())).toBeCloseTo(y0 + 7.071, 1);

  const rotation = page.getByRole("textbox", { name: "Rotate (absolute) Z", exact: true });
  await page.keyboard.press("PageUp");
  await expect(rotation).toHaveValue("45.00");
  await page.keyboard.press("PageDown");
  await expect(rotation).toHaveValue("0.00");

  await page.keyboard.press("+");
  await expect(row).toContainText("×2");
  await page.keyboard.press("-");
  await expect(row).toContainText("cube10.stl");
  await expect(row).not.toContainText("×2");
});
