import { mkdirSync, readFileSync, rmSync } from "node:fs";
import { expect } from "@playwright/test";
import { strFromU8, unzipSync } from "fflate";
import { test } from "./failureDiagnostics";
import { chooseProjectDrop, projectDropDialog } from "./projectDrop";
import { heldReplies, holdReplies, releaseReplies } from "./replyHold";
import {
  CASES,
  artifacts,
  file,
  fixture,
  importCase,
  importDialog,
  openPage,
  root,
  save,
  summary,
  waitReady,
} from "./colourImportHelpers";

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
  await dialog.getByRole("button", { name: "Close", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await expect(page.getByText("No objects", { exact: true })).toBeVisible();
  await expect(page.locator(".titlebar-title")).toHaveText("Ares");
  await page.keyboard.press("Control+z");
  await expect(page.getByText("No objects", { exact: true })).toBeVisible();
});

test("Cancel in the Processing window cancels the computation", async ({ page }) => {
  test.setTimeout(120_000);
  await openPage(page);
  await holdReplies(page);
  await page
    .getByTestId("import-input")
    .setInputFiles([file("test_two_color_sphere.obj"), file("test_two_color_sphere.mtl")]);
  const dialog = importDialog(page);
  const progress = dialog.getByRole("dialog", { name: "Processing", exact: true });
  await expect(progress).toBeVisible({ timeout: 30_000 });
  await expect.poll(() => heldReplies(page), { timeout: 5000 }).toBeGreaterThan(0);
  await progress.getByRole("button", { name: "Cancel", exact: true }).click();
  await releaseReplies(page);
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

test("mapping a cluster to an existing mixed filament keeps its slot order and paint codes", async ({ page }) => {
  test.setTimeout(180_000);
  await openPage(page);
  await page
    .getByTestId("import-input")
    .setInputFiles(`${root}tests/parity/mixed-filament-runtime/sequential-fixed-whole.3mf`);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  const dialog = await importCase(page, [file("test_two_color_sphere.obj"), file("test_two_color_sphere.mtl")]);
  await expect(dialog.locator(".ti-source-hex")).toHaveText(["# 1135B2", "# BF3F3F"]);
  await dialog.locator(".ti-target").first().click();
  const popup = dialog.getByRole("dialog", { name: "Filament Mapping", exact: true });
  const mixedSection = popup.locator("section").filter({ hasText: "Project Mixed Filaments" });
  await expect(mixedSection).toBeVisible();
  await expect(mixedSection.locator(".ti-numbered-swatch")).toHaveText("5");
  await mixedSection.locator(".ti-popup-row").first().click();
  await expect(dialog.locator(".ti-target").first().locator(".ti-numbered-swatch")).toHaveText("5");
  await dialog.getByRole("button", { name: "Confirm", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  const saved = summary(await save(page, "mtl-mixed"));
  expect(saved.colors).toEqual(["#F2754E", "#00FF00", "#BF3F3F", "#96A53B"]);
  expect(saved.paint.filter((code) => code === "1C")).toHaveLength(112);
  expect(saved.paint.filter((code) => code === "0C")).toHaveLength(112);
});

test("a batch with a two-object 3MF and a coloured GLB paints only the GLB object", async ({ page }) => {
  test.setTimeout(180_000);
  await openPage(page);
  await holdReplies(page);
  await page.getByTestId("import-input").setInputFiles([
    {
      name: "default-prisms.3mf",
      mimeType: "model/3mf",
      buffer: readFileSync(`${root}tests/parity/arachne/default-prisms.3mf`),
    },
    { name: "two_color_png.glb", mimeType: "model/gltf-binary", buffer: readFileSync(fixture("two_color_png.glb")) },
  ]);
  if (await projectDropDialog(page).isVisible()) await chooseProjectDrop(page, "Import geometry only");
  const dialog = importDialog(page);
  const progress = dialog.getByRole("dialog", { name: "Processing", exact: true });
  await expect(progress).toBeVisible({ timeout: 30_000 });
  await expect.poll(() => heldReplies(page), { timeout: 5000 }).toBeGreaterThan(0);
  await releaseReplies(page);
  await waitReady(dialog);
  await dialog.getByRole("button", { name: "Confirm", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  const path = await save(page, "mixed-batch");
  const entries = unzipSync(readFileSync(path));
  const models = Object.keys(entries).filter((name) => name.startsWith("3D/Objects/"));
  const painted = models.map((name) => ({
    name,
    triangles: [...strFromU8(entries[name]).matchAll(/<triangle [^>]*>/g)].filter((match) =>
      /paint_color="/.test(match[0]),
    ).length,
  }));
  expect(painted.filter((model) => model.triangles > 0)).toHaveLength(1);
  expect(painted.find((model) => model.triangles > 0)!.triangles).toBe(16384);
});

test("the textured OBJ Original preview samples the texture", async ({ page }) => {
  test.setTimeout(120_000);
  await openPage(page);
  const dialog = await importCase(page, [file("textured_png.obj"), file("textured_png.mtl"), file("two_color.png")]);
  await expect
    .poll(
      () =>
        dialog.locator("canvas").evaluate((canvas: HTMLCanvasElement) => {
          const copy = document.createElement("canvas");
          copy.width = canvas.width;
          copy.height = canvas.height;
          const context = copy.getContext("2d")!;
          context.drawImage(canvas, 0, 0);
          const data = context.getImageData(0, 0, copy.width, copy.height).data;
          let red = 0;
          let blue = 0;
          for (let index = 0; index < data.length; index += 4) {
            if (data[index] > data[index + 2] + 20) red++;
            if (data[index + 2] > data[index] + 20) blue++;
          }
          return red > 100 && blue > 100;
        }),
      { timeout: 15_000 },
    )
    .toBe(true);
  await page.screenshot({ path: `${artifacts}textured-dialog.png` });
});

test("the preview lights the sphere and maps the Multi-Color filaments like the original", async ({ page }) => {
  test.setTimeout(180_000);
  await page.addInitScript(() => {
    const config = JSON.parse(localStorage.getItem("ares.config")!);
    config.theme = "light";
    localStorage.setItem("ares.config", JSON.stringify(config));
  });
  await openPage(page);
  const dialog = await importCase(page, [file("test_two_color_sphere.obj"), file("test_two_color_sphere.mtl")]);
  const sample = () =>
    dialog.locator("canvas").evaluate((canvas: HTMLCanvasElement) => {
      const copy = document.createElement("canvas");
      copy.width = canvas.width;
      copy.height = canvas.height;
      const context = copy.getContext("2d")!;
      context.drawImage(canvas, 0, 0);
      const data = context.getImageData(0, 0, copy.width, copy.height).data;
      const pixel = (x: number, y: number) => {
        const at = (Math.round(y) * copy.width + Math.round(x)) * 4;
        return [data[at], data[at + 1], data[at + 2]];
      };
      const min = [Infinity, Infinity];
      const max = [-Infinity, -Infinity];
      for (let y = 0; y < copy.height; y += 2) {
        for (let x = 0; x < copy.width; x += 2) {
          const color = pixel(x, y);
          if (Math.max(...color) - Math.min(...color) > 25 && color[1] < 150 && (color[0] > 50 || color[2] > 50)) {
            min[0] = Math.min(min[0], x);
            min[1] = Math.min(min[1], y);
            max[0] = Math.max(max[0], x);
            max[1] = Math.max(max[1], y);
          }
        }
      }
      const cx = (min[0] + max[0]) / 2;
      const cy = (min[1] + max[1]) / 2;
      const radius = (max[0] - min[0] + max[1] - min[1]) / 4;
      return {
        lit: pixel(cx + 0.5 * radius, cy - 0.2 * radius),
        shadow: pixel(cx - 0.4 * radius, cy + 0.2 * radius),
        background: pixel(8, 8),
        hash: copy.toDataURL(),
      };
    });
  await expect
    .poll(
      async () => {
        const current = await sample();
        return Number.isFinite(current.lit[0]) && Math.abs(current.lit[0] - 232) <= 2;
      },
      { timeout: 15_000 },
    )
    .toBe(true);
  const before = await sample();
  for (const [actual, expected] of [
    [before.lit, [232, 77, 77]],
    [before.shadow, [176, 58, 58]],
    [before.background, [238, 238, 238]],
  ] as const) {
    for (let channel = 0; channel < 3; channel += 1) {
      expect(Math.abs(actual[channel] - expected[channel])).toBeLessThanOrEqual(2);
    }
  }
  await dialog.getByRole("tab", { name: "Multi-Color", exact: true }).click();
  await expect.poll(async () => (await sample()).hash !== before.hash, { timeout: 10_000 }).toBe(true);
  const painted = await sample();
  await dialog.locator(".ti-target").first().click();
  const popup = dialog.getByRole("dialog", { name: "Filament Mapping", exact: true });
  await popup
    .locator("section")
    .filter({ hasText: "Project Physical Filaments" })
    .locator(".ti-popup-row")
    .first()
    .click();
  await expect.poll(async () => (await sample()).hash !== painted.hash, { timeout: 10_000 }).toBe(true);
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
  await expect(repair).toHaveCount(0, { timeout: 120_000 });
  await expect(dialog.getByRole("dialog", { name: "Processing", exact: true })).toHaveCount(0, {
    timeout: 120_000,
  });
  if (!(await dialog.getByRole("button", { name: "Confirm", exact: true }).isEnabled())) {
    await dialog.getByRole("button", { name: "Apply", exact: true }).click();
  }
  await expect(dialog.getByRole("button", { name: "Confirm", exact: true })).toBeEnabled({
    timeout: 120_000,
  });
  await dialog.getByRole("button", { name: "Close", exact: true }).click();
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
  const names = ["Original", "Multi-Color", "4", "8", "16", "Auto", "Apply", "Confirm", "Skip Matching", "Close"];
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

test("the preview releases its WebGL context after twenty opens", async ({ page }) => {
  test.setTimeout(180_000);
  await openPage(page);
  for (let index = 0; index < 20; index += 1) {
    await page.getByTestId("import-input").setInputFiles([file("vertex_colors.obj")]);
    const dialog = importDialog(page);
    await expect(dialog).toBeVisible({ timeout: 30_000 });
    await dialog.getByRole("button", { name: "Close", exact: true }).click();
    await expect(dialog).toHaveCount(0);
    await expect(page.getByTestId("status")).not.toContainText("Loading", { timeout: 30_000 });
  }
  const lost = await page
    .locator("canvas")
    .first()
    .evaluate((canvas: HTMLCanvasElement) => {
      const context = canvas.getContext("webgl2") ?? canvas.getContext("webgl");
      return context ? context.isContextLost() : null;
    });
  expect(lost).toBe(false);
});
