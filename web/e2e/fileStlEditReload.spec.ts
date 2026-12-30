import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { importAppFixture, openApp, uiProbe } from "./platerOpsOracle";

const root = fileURLToPath(new URL("../../", import.meta.url));
const artifactDir = fileURLToPath(new URL("../../target/web-e2e/file-stl-edit-reload/", import.meta.url));
const fixture = `${root}tests/parity/planar-cut/split-disconnected.3mf`;
const rows = (page: Page) => page.getByTestId("object-list").getByRole("treeitem");
const toolbar = (page: Page) => page.getByRole("toolbar", { name: "Main toolbar" });

async function sliceAndSaveGcode(page: Page, path: string) {
  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 240_000 });
  const [download] = await Promise.all([
    page.waitForEvent("download"),
    page.getByRole("button", { name: "Export G-code file", exact: true }).click(),
  ]);
  await download.saveAs(path);
  return download.suggestedFilename();
}

/** Extrusion bounds and feature counts, independent of object order and whole-model centering. */
function geometry(gcode: string) {
  let x = 0;
  let y = 0;
  let minX = Infinity;
  let maxX = -Infinity;
  let minY = Infinity;
  let maxY = -Infinity;
  const types: Record<string, number> = {};
  for (const line of gcode.split(/\r?\n/)) {
    const type = /^;TYPE:(.*)$/.exec(line);
    if (type) types[type[1]] = (types[type[1]] ?? 0) + 1;
    if (!line.startsWith("G1 ")) continue;
    const nextX = /X(-?[0-9.]+)/.exec(line);
    const nextY = /Y(-?[0-9.]+)/.exec(line);
    const e = /E(-?[0-9.]+)/.exec(line);
    if (nextX) x = Number(nextX[1]);
    if (nextY) y = Number(nextY[1]);
    if (e && Number(e[1]) > 0 && (nextX || nextY)) {
      minX = Math.min(minX, x);
      maxX = Math.max(maxX, x);
      minY = Math.min(minY, y);
      maxY = Math.max(maxY, y);
    }
  }
  return {
    width: Number((maxX - minX).toFixed(3)),
    height: Number((maxY - minY).toFixed(3)),
    types,
  };
}

test("clone, move and split STL export reloads to the same slice as the session", async ({ page }) => {
  test.setTimeout(300_000);
  mkdirSync(artifactDir, { recursive: true });
  await openApp(page);
  await importAppFixture(page, "split-disconnected.3mf", new Uint8Array(readFileSync(fixture)));
  const printer = page.getByRole("button", { name: "Printer preset", exact: true });
  await printer.click();
  await page.getByRole("option", { name: "Generic Klipper Printer", exact: true }).click();
  await expect(printer).toHaveAttribute("title", "MyKlipper 0.4 nozzle");

  const object = rows(page).nth(1);
  await object.click();
  await expect(object).toHaveAttribute("aria-selected", "true");
  await page.keyboard.press("ControlOrMeta+k");
  const dialog = page.getByRole("dialog");
  await expect(dialog).toBeVisible();
  await dialog.getByLabel(/Auto arrange plate after cloning/).uncheck();
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog).toBeHidden();

  // Move the clone far enough not to overlap the original: +60 mm X, +20 mm Y.
  const positionX = page.getByRole("textbox", { name: "Position X", exact: true });
  const positionY = page.getByRole("textbox", { name: "Position Y", exact: true });
  await expect(positionX).toBeVisible();
  const x = Number(await positionX.inputValue());
  const y = Number(await positionY.inputValue());
  await positionX.fill((x + 60).toFixed(2));
  await positionX.press("Enter");
  await positionY.fill((y + 20).toFixed(2));
  await positionY.press("Enter");
  await expect
    .poll(async () =>
      Math.max(
        ...(await uiProbe(page)).objects.flatMap((item) => item.instances.map((instance) => instance.matrix[12])),
      ),
    )
    .toBeGreaterThan(x + 59);

  await toolbar(page).getByRole("button", { name: "Split to objects", exact: true }).click();
  const prompt = page.getByRole("dialog", { name: "Object with floating parts was detected" });
  if (await prompt.isVisible()) await prompt.getByRole("button", { name: "No", exact: true }).click();
  await expect.poll(async () => (await uiProbe(page)).objects.length).toBeGreaterThan(2);

  const sessionGcode = `${artifactDir}session.gcode`;
  const sessionName = await sliceAndSaveGcode(page, sessionGcode);

  await page.getByRole("button", { name: "File", exact: true }).click();
  await page
    .getByRole("menu", { name: "File", exact: true })
    .getByRole("menuitem", { name: "Export", exact: true })
    .hover();
  const [stl] = await Promise.all([
    page.waitForEvent("download"),
    page
      .getByRole("menu", { name: "Export", exact: true })
      .getByRole("menuitem", { name: "Export all objects as one STL...", exact: true })
      .click(),
  ]);
  const stlPath = `${artifactDir}${stl.suggestedFilename()}`;
  await stl.saveAs(stlPath);

  await page.getByRole("button", { name: "File", exact: true }).click();
  await page
    .getByRole("menu", { name: "File", exact: true })
    .getByRole("menuitem", { name: "New Project", exact: true })
    .click();
  // Plater.cpp:19265-19305: the dirty-project question is "Ares - Save"; No discards.
  const discard = page.getByRole("alertdialog", { name: "Ares - Save" });
  await expect(discard).toBeVisible();
  await discard.getByRole("button", { name: "No", exact: true }).click();
  await expect(discard).toHaveCount(0);
  await importAppFixture(page, stl.suggestedFilename(), new Uint8Array(readFileSync(stlPath)));
  const reloadedGcode = `${artifactDir}reloaded.gcode`;
  const reloadedName = await sliceAndSaveGcode(page, reloadedGcode);

  expect(geometry(readFileSync(reloadedGcode, "utf8"))).toEqual(geometry(readFileSync(sessionGcode, "utf8")));
  writeFileSync(
    `${artifactDir}result.json`,
    `${JSON.stringify({ sessionName, reloadedName, objects: (await uiProbe(page)).objects.length }, null, 2)}\n`,
  );
});
