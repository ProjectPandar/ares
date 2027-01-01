import { fileURLToPath } from "node:url";
import { expect, type Locator, type Page } from "@playwright/test";
import { FIRST_RUN_CONFIG, test } from "./failureDiagnostics";

const cube = fileURLToPath(new URL("../../tests/parity/cube10.stl", import.meta.url));
const printer = (page: Page) => page.getByRole("button", { name: "Printer preset", exact: true });
const process = (page: Page) => page.getByTestId("process-settings");
const variants = (page: Page) => process(page).getByRole("radiogroup", { name: "Extruder variant", exact: true });
const variant = (page: Page, name: string) => variants(page).getByRole("radio", { name, exact: true });
const outer = (page: Page) => process(page).getByRole("textbox", { name: "outer_wall_speed", exact: true });
const sync = (page: Page) => process(page).getByRole("button", { name: "Synchronize parameters", exact: true });
const dialog = (page: Page) => page.getByRole("dialog", { name: "Modify parameters of right nozzle", exact: true });

test.use({ firstRunConfig: false });

async function start(page: Page, model: string, preset: string, processName: string, filament: string) {
  await page.addInitScript((config) => localStorage.setItem("ares.config", JSON.stringify(config)), {
    ...FIRST_RUN_CONFIG,
    installedPrinters: { BBL: { [model]: ["0.4"] } },
    installedFilaments: [filament],
    printer: preset,
    printers: { [preset]: { filaments: [filament], process: processName } },
  });
  await page.goto("/#/prepare");
  await expect(printer(page)).toHaveAttribute("title", preset, { timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(cube);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  const mode = page.getByRole("slider", { name: "Settings mode" });
  const { width, height } = (await mode.boundingBox())!;
  await mode.click({ position: { x: width / 2, y: height / 2 } });
  await expect(mode).toHaveAttribute("aria-valuetext", "Advanced settings");
  await process(page).getByRole("tab", { name: "Speed", exact: true }).click();
}

async function commit(field: Locator, text: string) {
  await field.fill(text);
  await field.press("Enter");
}

const h2d = (page: Page) =>
  start(page, "Bambu Lab H2D", "Bambu Lab H2D 0.4 nozzle", "0.20mm Standard @BBL H2D", "Bambu PLA Basic @BBL H2D");

test("SyncExtruderParams copies the checked variant values, honours No, and reports no differences", async ({
  page,
}) => {
  test.setTimeout(300_000);
  await h2d(page);
  await expect(variants(page).getByRole("radio")).toHaveText(["Left SF", "Right SF"]);
  await expect(variant(page, "Left SF")).toBeChecked();
  await expect(outer(page)).toHaveValue("200");
  await commit(outer(page), "150");
  await expect(outer(page)).toHaveValue("150");
  await expect(sync(page)).toBeVisible();
  await expect(sync(page)).toBeEnabled();
  await sync(page).click();
  const ask = dialog(page);
  await expect(ask).toBeVisible();
  await expect(ask).toContainText(
    "Do you want to modify the following parameters of the right nozzle to that of the left nozzle?",
  );
  await expect(ask.locator("tr.unsaved-page")).toContainText("Speed");
  await expect(ask.locator("tr.unsaved-group")).toContainText("Other layers speed");
  const row = ask.locator("tr.unsaved-row").filter({ hasText: "Outer wall" });
  await expect(row).toHaveCount(1);
  await expect(row).toContainText("150");
  await expect(row).toContainText("200");
  const check = row.getByRole("checkbox");
  await expect(check).toBeChecked();
  await ask.getByRole("button", { name: "No", exact: true }).click();
  await expect(ask).toHaveCount(0);
  await variant(page, "Right SF").check();
  await expect(outer(page)).toHaveValue("200");
  await variant(page, "Left SF").check();
  await sync(page).click();
  await expect(ask).toBeVisible();
  await ask.getByRole("button", { name: "Yes", exact: true }).click();
  await expect(ask).toHaveCount(0);
  await expect(variant(page, "Left SF")).toBeChecked();
  await expect(outer(page)).toHaveValue("150");
  await expect(process(page).getByTestId("process-edited")).toBeVisible();
  await variant(page, "Right SF").check();
  await expect(outer(page)).toHaveValue("150");
  await variant(page, "Left SF").check();
  await commit(outer(page), "200");
  await expect(outer(page)).toHaveValue("200");
  await variant(page, "Right SF").check();
  await commit(outer(page), "170");
  await expect(outer(page)).toHaveValue("170");
  await variant(page, "Left SF").check();
  await variant(page, "Right SF").check();
  await sync(page).click();
  const notice = page.getByRole("dialog", { name: "Copy parameters", exact: true });
  await expect(notice.locator(".dialog-body")).toHaveText("No modifications need to be copied.");
  await notice.getByRole("button", { name: "OK", exact: true }).click();
  await expect(ask).toHaveCount(0);
  await variant(page, "Left SF").check();
  await commit(outer(page), "200");
  await variant(page, "Right SF").check();
  await commit(outer(page), "170");
  await expect(outer(page)).toHaveValue("170");
  await variant(page, "Left SF").check();
  await sync(page).click();
  await expect(notice.locator(".dialog-body")).toHaveText("No modifications need to be copied.");
  await notice.getByRole("button", { name: "OK", exact: true }).click();
  await process(page).getByRole("tab", { name: "Quality", exact: true }).click();
  const flow = process(page).getByRole("textbox", { name: "top_solid_infill_flow_ratio", exact: true });
  await commit(flow, "1.1");
  await expect(flow).toHaveValue("1.1");
  await process(page).getByRole("tab", { name: "Speed", exact: true }).click();
  await sync(page).click();
  await expect(notice.locator(".dialog-body")).toHaveText("No modifications need to be copied.");
  await notice.getByRole("button", { name: "OK", exact: true }).click();
  await expect(ask).toHaveCount(0);
  await process(page).getByRole("tab", { name: "Quality", exact: true }).click();
  await sync(page).click();
  await expect(ask).toBeVisible();
  await expect(ask.locator("tr.unsaved-row").filter({ hasText: "Top surface flow ratio" })).toHaveCount(1);
  await ask.getByRole("button", { name: "No", exact: true }).click();
});

test("a one-extruder printer has no synchronize button", async ({ page }) => {
  test.setTimeout(180_000);
  await start(
    page,
    "Bambu Lab P1S",
    "Bambu Lab P1S 0.4 nozzle",
    "0.20mm Standard @BBL P1S 0.4 nozzle",
    "Bambu PLA Basic @BBL P1S 0.4 nozzle",
  );
  await expect(variants(page)).toHaveCount(0);
  await expect(sync(page)).toHaveCount(0);
});
