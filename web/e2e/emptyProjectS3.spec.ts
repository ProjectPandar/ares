import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { FIRST_RUN_CONFIG, test } from "./failureDiagnostics";
import { choose } from "./lhPresets";

const root = fileURLToPath(new URL("../../", import.meta.url));
const STL = `${root}tests/parity/cube10.stl`;
const PROJECT = `${root}tests/parity/custom-gcode-overview/two-plates.3mf`;
const X1C = "Bambu Lab X1 Carbon 0.4 nozzle";
const P1S = "Bambu Lab P1S 0.4 nozzle";
const X1C_PLA = "Bambu PLA Basic @BBL X1C";
const P1S_PLA = "Bambu PLA Basic @BBL P1S 0.4 nozzle";
test.use({ firstRunConfig: false });

async function ready(page: Page) {
  await page.addInitScript(
    (config) => {
      if (localStorage.getItem("ares.config") === null) localStorage.setItem("ares.config", JSON.stringify(config));
    },
    {
      ...FIRST_RUN_CONFIG,
      installedPrinters: { BBL: { "Bambu Lab X1 Carbon": ["0.4"], "Bambu Lab P1S": ["0.4"] } },
      installedFilaments: [X1C_PLA, P1S_PLA],
      printer: X1C,
      printers: {
        [X1C]: { filaments: [X1C_PLA], process: "0.20mm Standard @BBL X1C" },
        [P1S]: { filaments: [P1S_PLA], process: "0.20mm Standard @BBL X1C" },
      },
    },
  );
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
}
const plateTree = (page: Page) => page.getByTestId("object-list").getByRole("treeitem", { name: /^Plate / });
const layerHeight = (page: Page) =>
  page.getByTestId("process-settings").getByRole("textbox", { name: "layer_height", exact: true });
async function dropFile(page: Page, name: string, path: string) {
  const encodedFile = readFileSync(path).toString("base64");
  const transfer = await page.evaluateHandle(
    ({ fileName, encoded }) => {
      const bytes = Uint8Array.from(atob(encoded), (char) => char.charCodeAt(0));
      const dt = new DataTransfer();
      dt.items.add(new File([bytes], fileName));
      return dt;
    },
    { fileName: name, encoded: encodedFile },
  );
  await page.getByTestId("workspace").dispatchEvent("drop", { dataTransfer: transfer });
}

test("a printer change in the empty project keeps the plates, names and locks", async ({ page }) => {
  await ready(page);
  const main = page.getByRole("toolbar", { name: "Main toolbar", exact: true });
  for (let index = 1; index < 3; index += 1) {
    await main.getByRole("button", { name: "Add plate", exact: true }).click();
    await expect(plateTree(page)).toHaveCount(index + 1);
  }
  await plateTree(page).nth(1).click({ button: "right" });
  await page
    .getByRole("menu", { name: "Plate menu", exact: true })
    .getByRole("menuitem", { name: "Edit Plate Name", exact: true })
    .click();
  const dialog = page.getByRole("dialog", { name: "Edit Plate Name", exact: true });
  await dialog.getByRole("textbox").fill("Second");
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await plateTree(page).nth(2).click({ button: "right" });
  await page
    .getByRole("menu", { name: "Plate menu", exact: true })
    .getByRole("menuitem", { name: "Lock", exact: true })
    .click();
  await choose(page, "mouse", "Printer preset", "System presets", "Bambu Lab P1S");
  await expect(page.getByRole("button", { name: "Printer preset", exact: true })).toHaveAttribute("title", P1S);
  await expect(plateTree(page)).toHaveCount(3);
  await expect(plateTree(page).nth(1)).toContainText("Plate 2 (Second)");
  await expect(plateTree(page).nth(2).getByRole("button", { name: "Lock plate 3" })).toHaveAttribute(
    "aria-pressed",
    "true",
  );
});

test("undoing the first object restores the empty project and redo restores the object", async ({ page }) => {
  await ready(page);
  await page.getByTestId("import-input").setInputFiles(STL);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await expect(page.getByTestId("object-count")).toHaveText("1");
  await page.keyboard.press("Control+z");
  await expect(page.getByTestId("object-count")).toHaveText("0");
  await expect(plateTree(page)).toHaveCount(1);
  await expect(page.getByRole("toolbar", { name: "Main toolbar", exact: true })).toBeVisible();
  await page.keyboard.press("Control+Shift+z");
  await expect(page.getByTestId("object-count")).toHaveText("1");
  await expect(page.getByTestId("object-list")).toContainText("cube10.stl");
});

test("reloading an untouched empty project asks no restore question", async ({ page }) => {
  await ready(page);
  await page.reload();
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await expect(page.getByRole("alertdialog")).toHaveCount(0);
  await expect(plateTree(page)).toHaveCount(1);
  await expect(page.locator(".titlebar-title")).toHaveText("Untitled - Ares");
});

test("dropping a model and a project into an empty project with changed presets asks the original questions", async ({
  page,
}) => {
  test.setTimeout(300_000);
  await ready(page);
  await layerHeight(page).fill("0.3");
  await layerHeight(page).press("Enter");
  await expect(layerHeight(page)).toHaveValue("0.3");
  await dropFile(page, "cube10.stl", STL);
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await expect(page.getByRole("alertdialog")).toHaveCount(0);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await expect(page.getByTestId("object-count")).toHaveText("1");

  await page.reload();
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await layerHeight(page).fill("0.3");
  await layerHeight(page).press("Enter");
  await dropFile(page, "two-plates.3mf", PROJECT);
  const question = page.getByRole("dialog", { name: "Load project", exact: true });
  await expect(question).toBeVisible({ timeout: 60_000 });
  await expect(question).toContainText("You have previously modified your settings.");
  await question.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(question).toHaveCount(0);
  await expect(plateTree(page)).toHaveCount(1);
  await expect(page.getByTestId("object-count")).toHaveText("0");
  await expect(layerHeight(page)).toHaveValue("0.3");
});
