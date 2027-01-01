import { mkdirSync, readFileSync, rmSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { strFromU8, unzipSync } from "fflate";
import { test } from "./failureDiagnostics";
import { downloadProjectFile } from "./projectDownload";

const root = fileURLToPath(new URL("../../", import.meta.url));
const fixture = (name: string) => `${root}tests/parity/texture-import/${name}`;
const artifacts = fileURLToPath(new URL("../../target/web-e2e/colour-import/", import.meta.url));

const file = (name: string) => ({
  name,
  mimeType: "application/octet-stream",
  buffer: readFileSync(fixture(name)),
});

async function openPage(page: Page) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
}

const importDialog = (page: Page) => page.getByRole("dialog", { name: "Import Model", exact: true });

async function waitReady(dialog: ReturnType<typeof importDialog>) {
  await expect(dialog).toBeVisible({ timeout: 120_000 });
  const repair = dialog.getByRole("dialog", { name: "Mesh repair", exact: true });
  await expect
    .poll(
      async () =>
        (await dialog.getByRole("button", { name: "Confirm", exact: true }).isEnabled()) || (await repair.isVisible()),
      { timeout: 120_000 },
    )
    .toBe(true);
  if (await repair.isVisible()) {
    await repair.getByRole("button", { name: "Repair and import", exact: true }).click();
  }
  await expect(dialog.getByRole("button", { name: "Confirm", exact: true })).toBeEnabled({
    timeout: 120_000,
  });
  await expect(dialog.getByRole("dialog", { name: "Processing" })).toHaveCount(0);
}

async function importCase(page: Page, files: { name: string; buffer: Buffer }[]) {
  await page
    .getByTestId("import-input")
    .setInputFiles(files.map(({ name, buffer }) => ({ name, mimeType: "application/octet-stream", buffer })));
  const dialog = importDialog(page);
  const progress = dialog.getByRole("dialog", { name: "Processing", exact: true });
  await expect(progress).toBeVisible({ timeout: 30_000 });
  await expect(progress.getByRole("button", { name: "Cancel", exact: true })).toBeVisible();
  await waitReady(dialog);
  return dialog;
}

function summary(path: string) {
  const entries = unzipSync(readFileSync(path));
  const settings = JSON.parse(strFromU8(entries["Metadata/project_settings.config"])) as {
    filament_colour: string[];
    filament_colour_type: string[];
    filament_type: string[];
  };
  const xml = strFromU8(entries["Metadata/model_settings.config"]);
  const modelName = Object.keys(entries).find((name) => name.startsWith("3D/Objects/"))!;
  const model = strFromU8(entries[modelName]);
  const triangles = [...model.matchAll(/<triangle [^>]*>/g)].map((match) => match[0]);
  const paint = triangles.map((triangle) => /paint_color="([^"]*)"/.exec(triangle)?.[1] ?? null);
  const extruders = [...xml.matchAll(/key="extruder" value="([^"]*)"/g)].map((match) => match[1]);
  return {
    colors: settings.filament_colour,
    colorTypes: settings.filament_colour_type,
    types: settings.filament_type,
    paint,
    extruders,
  };
}

async function save(page: Page, name: string) {
  const path = `${artifacts}${name}.3mf`;
  await downloadProjectFile(page, path);
  return path;
}

const CASES = [
  {
    name: "mtl3",
    files: ["test_two_color_sphere.obj", "test_two_color_sphere.mtl"],
    sources: ["# 1135B2", "# BF3F3F"],
  },
  { name: "glb", files: ["two_color_png.glb"], sources: ["# 6000BF", "# E7001F"] },
  { name: "vertex2", files: ["vertex_colors.obj"], sources: ["# 0000FF", "# FF0000"] },
] as const;

test.beforeAll(() => {
  rmSync(artifacts, { recursive: true, force: true });
  mkdirSync(artifacts, { recursive: true });
});

for (const item of CASES) {
  test(`${item.name}: default Import Model confirm, save and match the 2.5.5 project`, async ({ page }) => {
    test.setTimeout(300_000);
    await openPage(page);
    const dialog = await importCase(page, item.files.map(file));
    await expect(dialog.getByRole("tab", { name: "Original", exact: true })).toHaveAttribute("aria-selected", "true");
    await expect(dialog.getByRole("tab", { name: "Multi-Color", exact: true })).toBeEnabled();
    for (const preset of ["4", "8", "16"]) {
      await expect(dialog.getByRole("button", { name: preset, exact: true })).toBeEnabled();
    }
    await expect(dialog.getByRole("button", { name: "Auto", exact: true })).toHaveAttribute(
      "title",
      "Automatically determine the optimal color count only and recompute filament mapping",
    );
    await expect(dialog.getByRole("button", { name: "Apply", exact: true })).toHaveAttribute(
      "title",
      "Convert texture to painting using the specified color count and smooth level",
    );
    await expect(dialog.getByRole("spinbutton", { name: "Color Count", exact: true })).toHaveValue("2");
    await expect(dialog.getByRole("spinbutton", { name: "Smooth Level", exact: true })).toHaveValue("5");
    await expect(dialog.getByRole("checkbox", { name: "Auto-merge same filament", exact: true })).toBeChecked();
    await expect(dialog.locator(".ti-source-hex")).toHaveText([...item.sources]);
    await expect(dialog.getByText("Reminder: parameters changed, click Apply to take effect")).toHaveCount(0);
    await expect(dialog.getByRole("button", { name: "Decompose Color" })).toHaveCount(0);
    await expect(dialog.getByRole("button", { name: /One-click/ })).toHaveCount(0);

    const target = dialog.locator(".ti-target").first();
    await target.click();
    const popup = dialog.getByRole("dialog", { name: "Filament Mapping", exact: true });
    await expect(popup).toBeVisible();
    await expect(popup.getByRole("heading", { name: "Project Physical Filaments", exact: true })).toBeVisible();
    await expect(popup.getByRole("heading", { name: "New Physical Filaments", exact: true })).toBeVisible();
    await expect(popup.getByRole("heading", { name: "Project Mixed Filaments", exact: true })).toHaveCount(0);
    await expect(popup.getByRole("heading", { name: "New Mixed Filaments", exact: true })).toHaveCount(0);
    await expect(popup.locator(".ti-popup-row")).toHaveCount(3);
    await page.keyboard.press("Escape");
    await expect(popup).toHaveCount(0);
    await page.screenshot({ path: `${artifacts}${item.name}-dialog.png` });

    await dialog.getByRole("button", { name: "Confirm", exact: true }).click();
    await expect(dialog).toHaveCount(0);
    await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
    const savedPath = await save(page, item.name);
    const saved = summary(savedPath);
    const ref = summary(fixture(`${item.name}.3mf`));
    expect(saved.colors).toEqual(ref.colors);
    expect(saved.colors).toHaveLength(3);
    expect(saved.colorTypes).toEqual(ref.colorTypes);
    expect(saved.types).toEqual(ref.types);
    expect(saved.paint).toEqual(ref.paint);
    expect(saved.extruders).toEqual(ref.extruders);
  });
}

test("Cancel imports nothing and leaves no undo step", async ({ page }) => {
  test.setTimeout(120_000);
  await openPage(page);
  const dialog = await importCase(page, [file("test_two_color_sphere.obj"), file("test_two_color_sphere.mtl")]);
  await dialog.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await expect(page.getByText("No objects", { exact: true })).toBeVisible();
  await expect(page.locator(".titlebar-title")).toHaveText("Ares");
  await page.keyboard.press("Control+z");
  await expect(page.getByText("No objects", { exact: true })).toBeVisible();
});

test("Cancel in the Processing window cancels the computation", async ({ page }) => {
  test.setTimeout(120_000);
  await openPage(page);
  await page
    .getByTestId("import-input")
    .setInputFiles([file("test_two_color_sphere.obj"), file("test_two_color_sphere.mtl")]);
  const dialog = importDialog(page);
  const progress = dialog.getByRole("dialog", { name: "Processing", exact: true });
  await expect(progress).toBeVisible({ timeout: 30_000 });
  await progress.getByRole("button", { name: "Cancel", exact: true }).click({ force: true });
  await expect(dialog).toHaveCount(0);
  await expect(page.getByText("No objects", { exact: true })).toBeVisible();
  await expect(page.getByTestId("status")).not.toContainText("Loading", { timeout: 30_000 });
  await expect(page.locator(".titlebar-title")).toHaveText("Ares");
});

test("Skip Matching imports the plain model", async ({ page }) => {
  test.setTimeout(120_000);
  await openPage(page);
  const dialog = await importCase(page, [file("vertex_colors.obj")]);
  await dialog.getByRole("button", { name: "Skip Matching", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  const saved = summary(await save(page, "vertex-skip"));
  expect(saved.colors).toHaveLength(1);
  expect(saved.paint.every((code) => code === null)).toBe(true);
  expect(saved.paint).toHaveLength(24);
});

test("a changed parameter shows the reminder and count 2 plus Apply matches the reference", async ({ page }) => {
  test.setTimeout(180_000);
  await openPage(page);
  const dialog = await importCase(page, [file("test_two_color_sphere.obj"), file("test_two_color_sphere.mtl")]);
  const smooth = dialog.getByRole("spinbutton", { name: "Smooth Level", exact: true });
  await smooth.fill("6");
  await expect(dialog.getByText("Reminder: parameters changed, click Apply to take effect")).toBeVisible();
  await expect(dialog.getByRole("button", { name: "Confirm", exact: true })).toBeDisabled();
  await smooth.fill("5");
  const count = dialog.getByRole("spinbutton", { name: "Color Count", exact: true });
  await count.fill("2");
  await count.press("Enter");
  await dialog.getByRole("button", { name: "Apply", exact: true }).click();
  await waitReady(dialog);
  await expect(count).toHaveValue("2");
  await dialog.getByRole("button", { name: "Confirm", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  const saved = summary(await save(page, "mtl-count2"));
  const ref = summary(fixture("mtl3.3mf"));
  expect(saved.colors).toEqual(ref.colors);
  expect(saved.paint).toEqual(ref.paint);
});

test("the mesh repair question and both error windows", async ({ page }) => {
  test.setTimeout(120_000);
  await openPage(page);
  await page.getByTestId("import-input").setInputFiles([file("open_mesh.obj"), file("open_mesh.mtl")]);
  const dialog = importDialog(page);
  const repair = dialog.getByRole("dialog", { name: "Mesh repair", exact: true });
  await expect(repair).toBeVisible({ timeout: 120_000 });
  await expect(repair).toHaveText(
    /The mesh has non-manifold geometry or open boundaries\. You can import it as-is or repair it before importing\./,
  );
  await expect(repair.getByRole("button", { name: "Import without repair", exact: true })).toBeVisible();
  await repair.getByRole("button", { name: "Repair and import", exact: true }).click();
  await expect(dialog.getByRole("dialog", { name: "Error", exact: true })).toContainText(
    "Computation failed. Please adjust parameters and retry.",
  );
  await dialog
    .getByRole("dialog", { name: "Error", exact: true })
    .getByRole("button", { name: "OK", exact: true })
    .click();
  await expect(dialog.getByRole("dialog", { name: "Error", exact: true })).toHaveCount(0);
  await dialog.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await expect(page.getByTestId("status")).not.toContainText("Loading", { timeout: 30_000 });

  const corrupted = Buffer.from(readFileSync(fixture("two_color.png")));
  corrupted[0] ^= 0xff;
  const mtl = Buffer.from(readFileSync(fixture("textured_png.mtl")).toString().replace("two_color.png", "corrupt.png"));
  await page.getByTestId("import-input").setInputFiles([
    {
      name: "textured_png.obj",
      mimeType: "application/octet-stream",
      buffer: readFileSync(fixture("textured_png.obj")),
    },
    { name: "textured_png.mtl", mimeType: "application/octet-stream", buffer: mtl },
    { name: "corrupt.png", mimeType: "application/octet-stream", buffer: corrupted },
  ]);
  const warning = importDialog(page).getByRole("dialog", { name: "Texture Import Warning", exact: true });
  await expect(warning).toContainText(
    "Texture import failed. The model appears to contain texture data, but the texture import process could not be completed. The model will be imported as geometry only.",
    { timeout: 120_000 },
  );
  await warning.getByRole("button", { name: "OK", exact: true }).click();
  await expect(importDialog(page)).toHaveCount(0);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
});

test("at 390 x 844 every control is reachable with 44 px targets", async ({ page }) => {
  test.setTimeout(120_000);
  await page.setViewportSize({ width: 390, height: 844 });
  await openPage(page);
  const dialog = await importCase(page, [file("vertex_colors.obj")]);
  const names = ["Original", "Multi-Color", "4", "8", "16", "Auto", "Apply", "Confirm", "Skip Matching", "Cancel"];
  for (const name of names) {
    const control = dialog.getByRole(name === "Original" || name === "Multi-Color" ? "tab" : "button", {
      name,
      exact: true,
    });
    await control.scrollIntoViewIfNeeded();
    await expect(control).toBeVisible();
    const box = await control.boundingBox();
    expect(box!.height, `${name} height`).toBeGreaterThanOrEqual(44);
  }
  for (const name of ["Color Count", "Smooth Level"]) {
    const control = dialog.getByRole("spinbutton", { name, exact: true });
    await control.scrollIntoViewIfNeeded();
    const box = await control.boundingBox();
    expect(box!.height, `${name} height`).toBeGreaterThanOrEqual(44);
  }
  for (const label of ["Color Count", "Smooth Level"]) {
    const control = dialog.getByRole("slider", { name: label, exact: true });
    await control.scrollIntoViewIfNeeded();
    const box = await control.boundingBox();
    expect(box!.height, `${label} height`).toBeGreaterThanOrEqual(44);
  }
  const merge = dialog.locator(".ti-auto-merge");
  await merge.scrollIntoViewIfNeeded();
  const mergeBox = await merge.boundingBox();
  expect(mergeBox!.height).toBeGreaterThanOrEqual(44);
  const target = dialog.locator(".ti-target").first();
  await target.scrollIntoViewIfNeeded();
  expect((await target.boundingBox())!.height).toBeGreaterThanOrEqual(44);
  await target.click();
  const popup = dialog.getByRole("dialog", { name: "Filament Mapping", exact: true });
  const row = popup.locator(".ti-popup-row").first();
  await row.scrollIntoViewIfNeeded();
  expect((await row.boundingBox())!.height).toBeGreaterThanOrEqual(44);
  await page.keyboard.press("Escape");
  await expect(popup).toHaveCount(0);
  await expect(dialog.getByRole("tab", { name: "Multi-Color", exact: true })).toBeVisible();
  const overflow = await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth);
  expect(overflow).toBeLessThanOrEqual(0);
  await page.screenshot({ path: `${artifacts}mobile-dialog.png` });
});
