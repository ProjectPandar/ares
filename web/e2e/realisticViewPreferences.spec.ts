import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { FIRST_RUN_CONFIG, test } from "./failureDiagnostics";
import { importAppFixture } from "./platerOpsOracle";

const fixture = (name: string) =>
  readFileSync(fileURLToPath(new URL(`../../tests/parity/plater-shading/${name}`, import.meta.url)));

async function ready(page: Page) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
}

async function openGraphics(page: Page) {
  await page.getByRole("button", { name: "Menu", exact: true }).click();
  await page.getByRole("menuitem", { name: "Preferences", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "Preferences", exact: true });
  await expect(dialog).toBeVisible();
  await dialog.getByRole("tab", { name: "Graphics", exact: true }).click();
  return dialog;
}

test("Graphics has the S1 Realistic View rows with the 2.5.5 defaults and no inert Enable in Preview row", async ({
  page,
}) => {
  await ready(page);
  const dialog = await openGraphics(page);
  const groups = dialog.locator(".preferences-group h2");
  await expect(groups).toHaveText(["General", "Realistic View", "Anti-aliasing", "G-code Preview"]);
  const smooth = dialog.getByRole("checkbox", { name: "Smooth normals", exact: true });
  const phong = dialog.getByRole("checkbox", { name: "Phong shading", exact: true });
  const fxaa = dialog.getByRole("checkbox", { name: "FXAA post-processing", exact: true });
  const ssao = dialog.getByRole("checkbox", { name: "SSAO ambient occlusion", exact: true });
  await expect(smooth).not.toBeChecked();
  await expect(phong).toBeChecked();
  await expect(fxaa).not.toBeChecked();
  await expect(ssao).not.toBeChecked();
  await expect(dialog.getByRole("checkbox", { name: "Enable in Preview", exact: true })).not.toBeChecked();
  await expect(dialog.getByRole("checkbox", { name: "Glossy toolpaths", exact: true })).toBeChecked();
  await expect(dialog.getByRole("heading", { name: "Realistic View", exact: true })).toBeVisible();
});

test("Smooth normals and Phong shading persist in preferences and malformed values clean to defaults", async ({
  page,
}) => {
  await page.addInitScript(
    (config) => {
      if (sessionStorage.getItem("realistic-preferences-seeded")) return;
      sessionStorage.setItem("realistic-preferences-seeded", "1");
      localStorage.setItem("ares.config", JSON.stringify(config));
    },
    {
      ...FIRST_RUN_CONFIG,
      preferences: {
        smoothNormals: "yes",
        phongShading: 0,
        realisticPreview: "false",
        fxaaEnabled: "yes",
        phongSsao: 1,
      },
    },
  );
  await ready(page);
  let dialog = await openGraphics(page);
  await expect(dialog.getByRole("checkbox", { name: "Smooth normals", exact: true })).not.toBeChecked();
  await expect(dialog.getByRole("checkbox", { name: "Phong shading", exact: true })).toBeChecked();
  await expect(dialog.getByRole("checkbox", { name: "FXAA post-processing", exact: true })).not.toBeChecked();
  await expect(dialog.getByRole("checkbox", { name: "SSAO ambient occlusion", exact: true })).not.toBeChecked();
  await dialog.getByRole("checkbox", { name: "Smooth normals", exact: true }).check();
  await dialog.getByRole("checkbox", { name: "Phong shading", exact: true }).uncheck();
  await dialog.getByRole("checkbox", { name: "FXAA post-processing", exact: true }).check();
  await dialog.getByRole("checkbox", { name: "SSAO ambient occlusion", exact: true }).check();
  await page.keyboard.press("Escape");
  await expect(dialog).toBeHidden();
  expect(
    await page.evaluate(() => {
      const prefs = JSON.parse(localStorage.getItem("ares.config")!).preferences;
      return {
        smoothNormals: prefs.smoothNormals,
        phongShading: prefs.phongShading,
        realisticPreview: prefs.realisticPreview,
        realisticGloss: prefs.realisticGloss,
        fxaaEnabled: prefs.fxaaEnabled,
        phongSsao: prefs.phongSsao,
      };
    }),
  ).toEqual({
    smoothNormals: true,
    phongShading: false,
    realisticPreview: false,
    realisticGloss: true,
    fxaaEnabled: true,
    phongSsao: true,
  });
  await page.reload();
  await ready(page);
  dialog = await openGraphics(page);
  await expect(dialog.getByRole("checkbox", { name: "Smooth normals", exact: true })).toBeChecked();
  await expect(dialog.getByRole("checkbox", { name: "Phong shading", exact: true })).not.toBeChecked();
  await expect(dialog.getByRole("checkbox", { name: "FXAA post-processing", exact: true })).toBeChecked();
  await expect(dialog.getByRole("checkbox", { name: "SSAO ambient occlusion", exact: true })).toBeChecked();
});

test("View menu Realistic View toggles and survives a reload", async ({ page }) => {
  await ready(page);
  await importAppFixture(page, "shapes.3mf", fixture("shapes.3mf"));
  const openMenu = async () => {
    await page.getByRole("toolbar", { name: "Canvas toolbar" }).getByRole("button", { name: "View menu" }).click();
    return page.getByRole("menu", { name: "View menu" });
  };
  let menu = await openMenu();
  const realistic = menu.getByRole("menuitemcheckbox", { name: "Realistic View", exact: true });
  await expect(realistic).toBeVisible();
  await expect(realistic).toHaveAttribute("aria-checked", "false");
  await realistic.click();
  await expect(realistic).toHaveAttribute("aria-checked", "true");
  expect(await page.evaluate(() => JSON.parse(localStorage.getItem("ares.config")!).realisticView)).toBe(true);
  await page.reload();
  await ready(page);
  await importAppFixture(page, "shapes.3mf", fixture("shapes.3mf"));
  menu = await openMenu();
  await expect(menu.getByRole("menuitemcheckbox", { name: "Realistic View", exact: true })).toHaveAttribute(
    "aria-checked",
    "true",
  );
});
