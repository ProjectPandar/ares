import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { expect, type Page, type TestInfo } from "@playwright/test";
import { downloadProjectFile } from "./projectDownload";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { seedFirstRun, test } from "./failureDiagnostics";

const dome = fileURLToPath(new URL("../../tests/parity/object-layer-profiles/dome.3mf", import.meta.url));
const profileMember = "Metadata/layer_heights_profile.txt";

function profile(path: string) {
  const member = unzipSync(readFileSync(path))[profileMember];
  return member && strFromU8(member);
}

async function save(page: Page, info: TestInfo, name: string) {
  const path = info.outputPath(`${name}.3mf`);
  await downloadProjectFile(page, path);
  return { path, profile: profile(path) };
}

function layerSchedule(path: string) {
  return readFileSync(path, "utf8").match(/^;(?:Z|HEIGHT):[^\r\n]+/gm);
}

async function slice(page: Page, info: TestInfo, name: string) {
  const nav = page.getByRole("navigation");
  await nav.getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 120_000 });
  const pending = page.waitForEvent("download");
  await nav.getByRole("button", { name: "Export G-code file", exact: true }).click();
  const path = info.outputPath(`${name}.gcode`);
  await (await pending).saveAs(path);
  await page.getByRole("link", { name: "Prepare" }).click();
  return layerSchedule(path);
}

async function adaptiveDome(page: Page) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByTestId("import-input").setInputFiles(dome);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await page.getByTestId("object-list").getByText("fixed.stl", { exact: true }).click();
  await page.getByRole("button", { name: "Variable layer height", exact: true }).click();
  await page.getByRole("button", { name: "Adaptive", exact: true }).click();
  await expect(page.getByTestId("status")).toHaveText("Ready to slice");
  const done = page
    .getByRole("dialog", { name: "Variable layer height", exact: true })
    .getByRole("button", { name: "Done", exact: true });
  if (await done.isVisible()) await done.click();
}

test("the object list shows the variable layer height icon, opens the tool and fits the phone width", async ({
  page,
}) => {
  test.setTimeout(120_000);
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByTestId("import-input").setInputFiles(dome);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  const object = page.getByTestId("object-list").getByRole("treeitem").filter({ hasText: "fixed.stl" });
  await object.getByText("fixed.stl", { exact: true }).click();
  const toggle = page.getByRole("button", { name: "Variable layer height", exact: true });
  await toggle.click();
  await page.getByRole("button", { name: "Adaptive", exact: true }).click();
  await expect(page.getByTestId("status")).toHaveText("Ready to slice");
  const icon = page.getByRole("button", { name: "Variable layer height for fixed.stl", exact: true });
  await expect(icon).toBeVisible();
  await toggle.click();
  await icon.click();
  await expect(page.getByRole("dialog", { name: "Variable layer height", exact: true })).toBeVisible();
  await page.getByRole("button", { name: "Reset", exact: true }).click();
  await expect(icon).toHaveCount(0);

  await page.getByRole("button", { name: "Adaptive", exact: true }).click();
  await expect(icon).toBeVisible();
  await page.setViewportSize({ width: 390, height: 844 });
  await page.getByRole("button", { name: "Settings panel", exact: true }).click();
  const list = await page.getByTestId("object-list").boundingBox();
  const row = await object.boundingBox();
  expect(row!.x + row!.width).toBeLessThanOrEqual(list!.x + list!.width + 1);
});

test("the variable layer height panel and right bar follow the original window", async ({ page }) => {
  test.setTimeout(420_000);
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByTestId("import-input").setInputFiles(dome);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await page.getByTestId("object-list").getByText("fixed.stl", { exact: true }).click();
  await page.getByRole("button", { name: "Variable layer height", exact: true }).click();
  const panel = page.getByRole("dialog", { name: "Variable layer height", exact: true });
  await expect(panel).toBeVisible();
  await expect(panel.locator("h1")).toHaveCount(0);
  await expect(panel.getByRole("button", { name: "Close", exact: true })).toHaveCount(0);
  for (const name of ["Adaptive", "Smooth", "Reset", "Done"]) {
    await expect(panel.getByRole("button", { name, exact: true })).toBeVisible();
  }
  const help = panel.getByRole("button", { name: "Shortcuts", exact: true });
  await expect(help).toBeVisible();
  await help.hover();
  const tip = page.getByRole("tooltip");
  for (const text of [
    "Left mouse button",
    "Right mouse button",
    "Shift + Left mouse button",
    "Shift + Right mouse button",
    "Mouse wheel",
  ]) {
    await expect(tip).toContainText(text);
  }
  const brush = page.getByRole("group", { name: "Layer height brush" });
  const canvas = (await page.getByTestId("viewport").filter({ visible: true }).boundingBox())!;
  const bar = (await brush.boundingBox())!;
  expect(bar.width).toBe(70);
  expect(Math.abs(bar.x + bar.width - (canvas.x + canvas.width))).toBeLessThanOrEqual(1);
  expect(Math.abs(bar.y - canvas.y)).toBeLessThanOrEqual(1);
  expect(Math.abs(bar.height - canvas.height)).toBeLessThanOrEqual(1);
  await expect(panel.getByText("Brush width", { exact: true })).toHaveCount(0);
  await expect(panel.getByText("Layer thickness", { exact: true })).toHaveCount(0);

  await page.setViewportSize({ width: 390, height: 844 });
  const box = (await panel.boundingBox())!;
  expect(box.x).toBeGreaterThanOrEqual(0);
  expect(box.x + box.width).toBeLessThanOrEqual(390);
  await expect(panel.getByRole("button", { name: "Done", exact: true })).toBeVisible();
  await panel.getByRole("button", { name: "Done", exact: true }).click();
  await expect(panel).toHaveCount(0);
});

test("the variable layer height panel and controls fit a 390 x 844 touch screen", async ({ browser }) => {
  test.setTimeout(120_000);
  const context = await browser.newContext({ viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true });
  const page = await context.newPage();
  await seedFirstRun(page);
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByTestId("import-input").setInputFiles(dome);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await page.getByRole("button", { name: "Settings panel", exact: true }).click();
  await page.getByTestId("object-list").getByText("fixed.stl", { exact: true }).click();
  await page.getByRole("button", { name: "Settings panel", exact: true }).click();
  await page.getByRole("button", { name: "Variable layer height", exact: true }).click();
  const panel = page.getByRole("dialog", { name: "Variable layer height", exact: true });
  await expect(panel).toBeVisible();
  const box = (await panel.boundingBox())!;
  expect(box.x).toBeGreaterThanOrEqual(0);
  expect(box.y).toBeGreaterThanOrEqual(0);
  expect(box.x + box.width).toBeLessThanOrEqual(390);
  expect(box.y + box.height).toBeLessThanOrEqual(844);
  const controls = panel.locator("button, input[type='number'], input[type='range'], label.check");
  for (let index = 0; index < (await controls.count()); index += 1) {
    const control = controls.nth(index);
    const bounds = (await control.boundingBox())!;
    expect(bounds.width, `width of control ${index}`).toBeGreaterThanOrEqual(44);
    expect(bounds.height, `height of control ${index}`).toBeGreaterThanOrEqual(44);
  }
  await context.close();
});

test("opening the tool with mixed color sublayer warns and selection loss closes it", async ({ page }, info) => {
  test.setTimeout(420_000);
  const members = unzipSync(readFileSync(dome));
  const settings = JSON.parse(strFromU8(members["Metadata/project_settings.config"]!)) as Record<string, unknown>;
  settings.enable_mixed_color_sublayer = "1";
  members["Metadata/project_settings.config"] = strToU8(JSON.stringify(settings, null, 4));
  const input = info.outputPath("mixed-sublayer-dome.3mf");
  writeFileSync(input, zipSync(members));
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByTestId("import-input").setInputFiles(input);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await page.getByTestId("object-list").getByText("fixed.stl", { exact: true }).click();
  const toggle = page.getByRole("button", { name: "Variable layer height", exact: true });
  await toggle.click();
  const warning = page.getByRole("dialog", { name: "Warning", exact: true });
  await expect(warning).toBeVisible();
  await expect(warning).toContainText(
    "Using variable layer height together with mixed color sublayer may result in poor color mixing quality.",
  );
  await warning.getByRole("checkbox", { name: "Don't show again", exact: true }).check();
  await warning.getByRole("button", { name: "OK", exact: true }).click();
  await expect(warning).toHaveCount(0);
  await expect
    .poll(() =>
      page.evaluate(() => ({
        key: localStorage.getItem("no_warn_mixed_sublayer_variable_layer"),
        config: (JSON.parse(localStorage.getItem("ares.config")!) as { noWarnMixedSublayerVariableLayer?: boolean })
          .noWarnMixedSublayerVariableLayer,
      })),
    )
    .toEqual({ key: null, config: true });
  const panel = page.getByRole("dialog", { name: "Variable layer height", exact: true });
  await expect(panel).toBeVisible();
  await toggle.click();
  await toggle.click();
  await expect(warning).toHaveCount(0);
  await expect(panel).toBeVisible();

  // Losing the selection closes the tool, and selecting the object again does not reopen it.
  await page.getByRole("button", { name: "Edit", exact: true }).click();
  await page
    .getByRole("menu", { name: "Edit", exact: true })
    .getByRole("menuitem", { name: "Deselect All", exact: true })
    .click();
  await expect(panel).toHaveCount(0);
  await page.getByTestId("object-list").getByText("fixed.stl", { exact: true }).click();
  await expect(panel).toHaveCount(0);

  // Move and Measure stay open beside the tool; opening the tool closes Move.
  await toggle.click();
  await expect(panel).toBeVisible();
  await page.keyboard.press("m");
  const move = page.getByRole("toolbar", { name: "Gizmos" }).getByRole("button", { name: /^Move/ });
  await expect(move).toHaveAttribute("aria-pressed", "true");
  await expect(panel).toBeVisible();
  await page.keyboard.press("u");
  await expect(panel).toBeVisible();
  await expect(page.getByRole("region", { name: "Measure", exact: true })).toBeVisible();
  await page.keyboard.press("m");
  await expect(move).toHaveAttribute("aria-pressed", "true");
  await toggle.click();
  await expect(panel).toHaveCount(0);
  await toggle.click();
  await expect(panel).toBeVisible();
  await expect(move).toHaveAttribute("aria-pressed", "false");
});

test("the layer height profile after cut, rotate and scale follows the window", async ({ page }, info) => {
  test.setTimeout(420_000);
  const window = process.env.ARES_E2E_LAYER_HEIGHT_S5;
  const cases = [
    {
      name: "cut",
      apply: async () => {
        await page.getByRole("toolbar", { name: "Gizmos" }).getByRole("button", { name: "Cut", exact: true }).click();
        const panel = page.locator(".cut-panel");
        await panel.getByLabel("Cut position", { exact: true }).fill("3");
        await panel.getByRole("button", { name: "Perform cut", exact: true }).click();
        await expect(panel).toHaveCount(0);
      },
    },
    {
      name: "rotate-x",
      apply: async () => {
        const field = page.getByRole("textbox", { name: "Rotate (relative) X", exact: true });
        await field.fill("90");
        await field.press("Enter");
        await expect(page.getByRole("textbox", { name: "Rotate (absolute) X", exact: true })).toHaveValue("90.00");
      },
    },
    {
      name: "scale-x",
      apply: async () => {
        await page.getByRole("checkbox", { name: "Uniform scale" }).uncheck();
        const field = page.getByRole("textbox", { name: "Scale X", exact: true });
        await field.fill("150");
        await field.press("Enter");
        await expect(field).toHaveValue("150.00");
      },
    },
    {
      name: "scale-z",
      apply: async () => {
        await page.getByRole("checkbox", { name: "Uniform scale" }).uncheck();
        const field = page.getByRole("textbox", { name: "Scale Z", exact: true });
        await field.fill("200");
        await field.press("Enter");
        await expect(field).toHaveValue("200.00");
      },
    },
  ];
  for (const item of cases) {
    await test.step(item.name, async () => {
      await adaptiveDome(page);
      await item.apply();
      await expect(page.getByTestId("status")).toHaveText("Ready to slice");
      const saved = await save(page, info, `s5-${item.name}`);
      if (window)
        expect(saved.profile, `${item.name} profile member`).toBe(profile(join(window, `norm-${item.name}.3mf`)));
      // Compare the slice of the saved project: the archive stores the profile at six decimals,
      // while the live session keeps the generated f64 values.
      await page.goto("/");
      await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
      await page.getByTestId("import-input").setInputFiles(saved.path);
      await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
      const schedule = await slice(page, info, `s5-${item.name}`);
      if (window) {
        expect(schedule, `${item.name} sliced layer heights`).toEqual(
          layerSchedule(join(window, `native-${item.name}`, "plate_1.gcode")),
        );
      }
    });
  }
});
