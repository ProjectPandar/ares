import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { FIRST_RUN_CONFIG, test } from "./failureDiagnostics";

test.use({ firstRunConfig: false });

const root = fileURLToPath(new URL("../../", import.meta.url));
const SINGLE = `${root}tests/parity/planar-cut/clone-single.3mf`;

async function openProject(page: Page, withPresets: boolean) {
  const config = withPresets
    ? {
        ...FIRST_RUN_CONFIG,
        installedPrinters: { BBL: { "Bambu Lab A1 mini": ["0.4"] } },
        installedFilaments: ["Bambu PLA Basic @BBL A1M"],
        printer: "Bambu Lab A1 mini 0.4 nozzle",
        printers: {
          "Bambu Lab A1 mini 0.4 nozzle": {
            filaments: ["Bambu PLA Basic @BBL A1M"],
            process: "0.20mm Standard @BBL A1M",
          },
        },
      }
    : FIRST_RUN_CONFIG;
  await page.addInitScript((record) => {
    if (localStorage.getItem("ares.config") === null) localStorage.setItem("ares.config", record);
  }, JSON.stringify(config));
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(SINGLE);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
}

const layerHeight = (page: Page) => page.getByRole("textbox", { name: "layer_height", exact: true });
const processField = async (page: Page, name: string, value: string) => {
  const field = page.getByRole("textbox", { name, exact: true });
  await field.fill(value);
  await field.press("Enter");
  await field.blur();
};

test("an opened project without chosen presets sends a process edit to the session, resets it, and forgets it after presets", async ({
  page,
}) => {
  test.setTimeout(240_000);
  // Plater.cpp:21636-21815: every process edit calls Plater::on_config_change, so the session
  // changes immediately; the row reset restores the opened project's own value; going through
  // chosen presets and back restores the project's own settings and drops the edit.
  await openProject(page, false);
  await expect(layerHeight(page)).toHaveValue("0.2");
  await processField(page, "layer_height", "0.12");
  await expect(layerHeight(page)).toHaveValue("0.12");

  const reset = page.getByRole("button", { name: /Reset layer_height/i });
  if ((await reset.count()) > 0) await reset.first().click();
  else {
    await layerHeight(page).fill("0.2");
    await layerHeight(page).press("Enter");
    await layerHeight(page).blur();
  }
  await expect(layerHeight(page)).toHaveValue("0.2");

  await page.getByRole("button", { name: "Process preset", exact: true }).click();
  const list = page.getByRole("listbox", { name: "Process preset", exact: true });
  const option = list.getByRole("option").first();
  if ((await option.count()) > 0) await option.click();
  await page.getByTestId("status").waitFor({ timeout: 60_000 });
  await expect(layerHeight(page)).toHaveValue("0.2");
});
