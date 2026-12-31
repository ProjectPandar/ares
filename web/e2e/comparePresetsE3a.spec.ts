import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { choosePrinterOption } from "./printerOptions";

test.use({ firstRunConfig: false });

async function setup(page: Page) {
  test.setTimeout(180_000);
  await page.goto("/");
  const wizard = page.getByRole("dialog", { name: "Printer Selection" });
  await wizard.getByRole("button", { name: "BBL", exact: true }).click();
  await wizard.getByRole("checkbox", { name: "All Bambu Lab models", exact: true }).check();
  await wizard.getByRole("button", { name: "Creality", exact: true }).click();
  await wizard.getByRole("checkbox", { name: "Creality Ender-3", exact: true }).check();
  await wizard.getByRole("button", { name: "Next", exact: true }).click();
  const filaments = page.getByRole("dialog", { name: "Filament Selection" });
  await filaments.getByRole("button", { name: "Finish", exact: true }).click({ timeout: 120_000 });
  await expect(filaments).toHaveCount(0, { timeout: 120_000 });
  await page.getByRole("button", { name: "Printer preset", exact: true }).click();
  await page
    .getByRole("listbox", { name: "Printer preset", exact: true })
    .getByRole("option", { name: "Bambu Lab X1 Carbon", exact: true })
    .click();
  await choosePrinterOption(page.getByRole("button", { name: "Nozzle diameter", exact: true }), "0.4 mm");
  await expect(page.getByRole("button", { name: "Printer preset", exact: true })).toHaveAttribute(
    "title",
    "Bambu Lab X1 Carbon 0.4 nozzle",
    { timeout: 60_000 },
  );
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
}

test("long start G-code is shortened, complete in FullCompare and wraps at 320px", async ({ page }) => {
  await setup(page);
  await page.getByTestId("sidebar").getByRole("button", { name: "Compare presets", exact: true }).click();
  const box = page.getByRole("dialog", { name: "Compare presets", exact: true });
  await box.getByRole("button", { name: "Right printer preset", exact: true }).click();
  await box
    .getByRole("listbox", { name: "Right printer preset", exact: true })
    .getByRole("option", { name: "Creality Ender-3 0.4 nozzle", exact: true })
    .click();
  await expect(box).toHaveAttribute("aria-busy", "false");
  await expect(
    box.getByText('"Bambu Lab X1 Carbon 0.4 nozzle" vs "Creality Ender-3 0.4 nozzle"', { exact: true }),
  ).toBeVisible();
  const row = box.locator('[data-option="machine_start_gcode"]');
  await expect(row).toHaveCount(1);
  await expect(row).toContainText("Start G-code");
  const old = row.locator(".compare-old");
  await expect(old).toHaveText(/\.\.\.$/);
  expect((await old.textContent())!.length).toBeLessThanOrEqual(33);
  await row.dblclick();
  const full = page.locator("dialog.unsaved-compare-dialog");
  await expect(full).toBeVisible();
  await expect(full.locator(".unsaved-compare-column h3")).toHaveText(["Left Preset Value", "Right Preset Value"]);
  const left = full.locator(".unsaved-compare-text").first();
  await expect(left).toContainText(";===== machine: X1-0.4");
  await expect(left).toContainText(";===== prepare print temperature and material end =====");
  await page.setViewportSize({ width: 320, height: 640 });
  const fit = await full.evaluate((el) => {
    const bounds = el.getBoundingClientRect();
    const fields = [...el.querySelectorAll(".unsaved-compare-text")].map((field) => ({
      scrollWidth: field.scrollWidth,
      clientWidth: field.clientWidth,
      left: field.getBoundingClientRect().left,
      right: field.getBoundingClientRect().right,
    }));
    return { left: bounds.left, right: bounds.right, fields };
  });
  expect(fit.left).toBeGreaterThanOrEqual(0);
  expect(fit.right).toBeLessThanOrEqual(320);
  for (const field of fit.fields) {
    expect(field.scrollWidth).toBeLessThanOrEqual(field.clientWidth + 1);
    expect(field.left).toBeGreaterThanOrEqual(0);
    expect(field.right).toBeLessThanOrEqual(320);
  }
  await full.getByRole("button", { name: "OK", exact: true }).click();
  await expect(full).toHaveCount(0);
  await row.click({ button: "right" });
  await expect(full).toBeVisible();
});

test("compare tree hides advanced vector rows in Simple and shows them in Advanced", async ({ page }) => {
  await setup(page);
  await page.getByTestId("sidebar").getByRole("button", { name: "Compare presets", exact: true }).click();
  const box = page.getByRole("dialog", { name: "Compare presets", exact: true });
  await box.getByRole("button", { name: "Left process preset", exact: true }).click();
  await box
    .getByRole("listbox", { name: "Left process preset", exact: true })
    .getByRole("option", { name: "0.20mm Strength @BBL X1C", exact: true })
    .click();
  await expect(box).toHaveAttribute("aria-busy", "false");
  await expect(box.getByText("Wall loops", { exact: true })).toBeVisible();
  await expect(box.getByText("Other layers speed", { exact: true })).toHaveCount(0);
  await box.locator("header button.close").click();
  await expect(box).toHaveCount(0);
  const switcher = page.getByTestId("sidebar").getByRole("slider", { name: "Settings mode" });
  const slider = (await switcher.boundingBox())!;
  await switcher.click({ position: { x: slider.width / 2, y: slider.height / 2 } });
  await expect(switcher).toHaveAttribute("aria-valuetext", "Advanced settings");
  await page.getByTestId("sidebar").getByRole("button", { name: "Compare presets", exact: true }).click();
  await box.getByRole("button", { name: "Left process preset", exact: true }).click();
  await box
    .getByRole("listbox", { name: "Left process preset", exact: true })
    .getByRole("option", { name: "0.20mm Strength @BBL X1C", exact: true })
    .click();
  await expect(box).toHaveAttribute("aria-busy", "false");
  await expect(box.getByText("Other layers speed", { exact: true })).toBeVisible();
  const inner = box.locator(".compare-option").filter({ has: page.getByText("Inner wall", { exact: true }) });
  await expect(inner).toHaveCount(1);
  await expect(inner).toContainText("300");
});

test("machine Simple shows hidden retraction, wipe and thumbnails rows but not Z-hop type", async ({ page }) => {
  await setup(page);
  await page.getByTestId("sidebar").getByRole("button", { name: "Compare presets", exact: true }).click();
  const box = page.getByRole("dialog", { name: "Compare presets", exact: true });
  await box.getByRole("button", { name: "Right printer preset", exact: true }).click();
  await box
    .getByRole("listbox", { name: "Right printer preset", exact: true })
    .getByRole("option", { name: "Creality Ender-3 0.4 nozzle", exact: true })
    .click();
  await expect(box).toHaveAttribute("aria-busy", "false");
  const shown = [
    "retraction_length",
    "retraction_speed",
    "deretraction_speed",
    "retraction_minimum_travel",
    "wipe_distance",
    "retract_before_wipe",
    "z_hop",
    "retract_lift_below",
    "retract_length_toolchange",
    "machine_max_speed_x",
    "thumbnails",
    "use_3mf",
  ];
  for (const key of shown) await expect(box.locator(`[data-option^="${key}"]`)).not.toHaveCount(0);
  await expect(box.locator('[data-option^="retraction_length#"]')).toHaveCount(2);
  await expect(box.locator('[data-option^="z_hop_types"]')).toHaveCount(0);
});
