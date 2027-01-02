// "Ramming customization" (WipeTowerDialog.cpp:65-236, RammingChart.cpp): the stored texts are those that the window of
// 2.5.5 saved into the project after the same steps.
import { mkdirSync, readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Locator, type Page } from "@playwright/test";
import { strFromU8, unzipSync } from "fflate";
import { test } from "./failureDiagnostics";
import { downloadProjectFile } from "./projectDownload";

const root = fileURLToPath(new URL("../../", import.meta.url));
const artifacts = `${root}target/web-e2e/ramming-dialog/`;
const start = `${root}tests/parity/plater-selection/multi-selection.3mf`;
const POINTS = "| 0.05 6.6 0.45 6.8 0.95 7.8 1.45 8.3 1.95 9.7 2.45 10 2.95 7.6 3.45 7.6 3.95 7.6 4.45 7.6 4.95 7.6";

async function openFilament(page: Page) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(start);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  const mode = page.getByTestId("sidebar").getByRole("slider", { name: "Settings mode" });
  await mode.press("End");
  await expect(mode).toHaveAttribute("aria-valuetext", "Expert settings");
  await page.getByRole("button", { name: "Edit filament 1 settings", exact: true }).click();
  const filament = page.getByRole("dialog", { name: "Filament settings", exact: true });
  await filament.getByRole("tab", { name: "Multimaterial", exact: true }).click();
  return filament;
}

async function openRamming(filament: Locator) {
  const page = filament.page();
  await filament.getByRole("button", { name: "Set …", exact: true }).click();
  const warning = page.getByRole("alertdialog", { name: "Warning", exact: true });
  await expect(warning).toContainText("incorrect adjustment will likely lead to jams");
  await page.screenshot({ path: `${artifacts}warning.png` });
  await warning.getByRole("button", { name: "OK", exact: true }).click();
  const ramming = page.getByRole("dialog", { name: "Ramming customization", exact: true });
  await expect(ramming.getByTestId("ramming-point")).toHaveCount(11);
  return ramming;
}

/** Moves the point at 0.95 s up by 106 pixels of the original's chart. */
async function dragUp(ramming: Locator) {
  const { mouse } = ramming.page();
  const point = (await ramming.getByTestId("ramming-point").nth(2).boundingBox())!;
  const chart = (await ramming.getByRole("img", { name: "Ramming line" }).boundingBox())!;
  const [x, y] = [point.x + point.width / 2, point.y + point.height / 2];
  await mouse.move(x, y);
  await mouse.down();
  await mouse.move(x, y - 106 * (chart.width / 480), { steps: 8 });
  await mouse.up();
}

const press = (name: string, times: number) => async (ramming: Locator) => {
  for (let count = 0; count < times; count += 1) await ramming.getByRole("button", { name, exact: true }).click();
};

const CASES: { name: string; edit?: (ramming: Locator) => Promise<void>; text: string }[] = [
  {
    name: "OK without a change",
    text: `120 100 6.67742 6.87097 7.16129 7.64516 7.93548 8.12903 8.70968 9.48387 9.96774 10.0645${POINTS}`,
  },
  {
    name: "one point dragged up",
    edit: dragUp,
    text: `120 100 6 6.87097 14.7097 24.6774 23.7097 13.4516 7.16129 8.22581 10.1613 10.2581${POINTS.replace("0.95 7.8", "0.95 28.3161")}`,
  },
  {
    name: "one point dragged up with Ctrl",
    edit: async (ramming) => {
      const { keyboard } = ramming.page();
      await keyboard.down("Control");
      await dragUp(ramming);
      await keyboard.up("Control");
    },
    text: `120 100${" 28.2581".repeat(10)}${POINTS.replace(/(\d\.\d5) [\d.]+/g, "$1 28.3161")}`,
  },
  {
    name: "two steps less time",
    edit: press("Decrease Time", 2),
    text: `120 100 6.67742 6.87097 7.25806 7.74194 7.93548 8.12903 8.80645 9.48387${POINTS}`,
  },
  {
    name: "two steps more time",
    edit: press("Increase Time", 2),
    text: `120 100 6.67742 6.87097 7.16129 7.64516 7.93548 8.12903 8.6129 9.3871 10.0645 10.1613 9.3871 8.22581${POINTS}`,
  },
  {
    name: "one percent more width",
    edit: press("Increase Width", 1),
    text: `121 100 6.67742 6.87097 7.16129 7.64516 7.93548 8.12903 8.70968 9.48387 9.96774 10.0645${POINTS}`,
  },
];

for (const { name, edit, text } of CASES) {
  test(`${name} stores the original's text`, async ({ page }) => {
    mkdirSync(artifacts, { recursive: true });
    const filament = await openFilament(page);
    const ramming = await openRamming(filament);
    await edit?.(ramming);
    await page.screenshot({ path: `${artifacts}${name.replaceAll(" ", "-")}.png` });
    await ramming.getByRole("button", { name: "OK", exact: true }).click();
    await expect(ramming).toHaveCount(0);
    await expect(filament.getByTestId("filament-edited")).toContainText("1 modified option");
    await filament.locator("button.close").first().click();
    const saved = `${artifacts}${name.replaceAll(" ", "-")}.3mf`;
    await downloadProjectFile(page, saved);
    const config = JSON.parse(strFromU8(unzipSync(readFileSync(saved))["Metadata/project_settings.config"]!));
    expect(config.filament_ramming_parameters).toEqual([text]);
    expect(config.different_settings_to_system).toEqual(["", "filament_ramming_parameters", ""]);
  });
}

test("Cancel keeps the stored text", async ({ page }) => {
  const filament = await openFilament(page);
  const ramming = await openRamming(filament);
  const box = (await ramming.boundingBox())!;
  expect(Math.abs(box.y * 2 + box.height - page.viewportSize()!.height), "the window is centred").toBeLessThan(2);
  await press("Increase Width", 1)(ramming);
  await expect(ramming.getByRole("spinbutton", { name: "Width", exact: true })).toHaveValue("121");
  await ramming.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(ramming).toHaveCount(0);
  await expect(filament.getByTestId("filament-edited")).toContainText("0 modified options");
});
