import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { project, setView } from "./groupTransformPointer";
import { importAppFixture, openApp, uiProbe } from "./platerOpsOracle";
import { fixture as sectionFixture, poll, viewport } from "./measureFixture";
import { pixel } from "./pixels";

const root = fileURLToPath(new URL("../../", import.meta.url));
const cubeFixture = readFileSync(`${root}tests/parity/orca_cli_ender3.3mf`);
const positionZ = (page: Page) => page.getByRole("textbox", { name: "Position Z", exact: true });

async function setZ(page: Page, value: string) {
  await positionZ(page).fill(value);
  await positionZ(page).press("Enter");
}

async function whiteAt(page: Page, point: [number, number]) {
  const rgb = (await pixel(page, point)).split(",").map(Number);
  return rgb.every((value) => value >= 200);
}

test("a cube sunk below the bed draws the white sinking contour at the bed plane", async ({ page }) => {
  test.setTimeout(180_000);
  await openApp(page);
  await importAppFixture(page, "cube10.3mf", new Uint8Array(cubeFixture));
  await poll(async () => (await uiProbe(page)).objects.length).toBe(1);
  await page.getByTestId("object-list").getByRole("treeitem").nth(1).click();
  await page.getByRole("button", { name: "Fit to plate" }).click();
  await poll(async () => viewport(page).getAttribute("data-drawing")).toBe(null);
  await setView(page, "Top");
  const at = await project(page, [104.85, 110.0, 0.015]);
  expect(await whiteAt(page, at), "cube standing on the bed has no contour").toBe(false);
  await setZ(page, "-3");
  await poll(async () => positionZ(page).inputValue()).toBe("-3.00");
  await expect.poll(() => whiteAt(page, at), "contour point is white").toBe(true);
  const beside = (await pixel(page, [at[0] + 5, at[1]])).split(",").map(Number);
  expect(
    beside.some((value) => value >= 200),
    "5 px beside the contour is not white",
  ).toBe(false);
  void sectionFixture;
});
