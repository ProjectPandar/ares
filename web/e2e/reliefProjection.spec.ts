import { expect } from "@playwright/test";
import { test } from "./failureDiagnostics";
import {
  WINDOW_CASES,
  addCube,
  openReady,
  openTextureTool,
  repositoryRoot,
  texturePanel,
  viewport,
} from "./textureDisplacementProject";
import { shownTab } from "./shownTab";

async function deleteAllObjects(page: Parameters<typeof viewport>[0]) {
  await page.getByRole("button", { name: "Edit", exact: true }).click();
  const remove = page.getByRole("menuitem", { name: "Delete All", exact: true });
  await expect(remove).toBeEnabled();
  await remove.click();
  await expect(page.getByTestId("object-count")).toHaveText("0");
}

test("Face paints the two triangles of the clicked box side", async ({ page }) => {
  test.setTimeout(180_000);
  await openReady(page, `${repositoryRoot}${WINDOW_CASES[0].window}`);
  await deleteAllObjects(page);
  await addCube(page);
  await openTextureTool(page, /Cube/);
  await shownTab(page).getByTestId("view-toolbar").getByRole("button", { name: "Front", exact: true }).click();
  await texturePanel(page).getByRole("button", { name: "Face", exact: true }).click();
  const canvas = (await viewport(page).locator("canvas").boundingBox())!;
  await page.mouse.click(canvas.x + canvas.width / 2, canvas.y + canvas.height / 2 - 20);
  await expect(viewport(page)).toHaveAttribute("data-painted", "1", { timeout: 30_000 });
});

test("Connected area fills the flat box side", async ({ page }) => {
  test.setTimeout(180_000);
  await openReady(page, `${repositoryRoot}${WINDOW_CASES[0].window}`);
  await deleteAllObjects(page);
  await addCube(page);
  await openTextureTool(page, /Cube/);
  await shownTab(page).getByTestId("view-toolbar").getByRole("button", { name: "Front", exact: true }).click();
  await texturePanel(page).getByRole("button", { name: "Connected area", exact: true }).click();
  const canvas = (await viewport(page).locator("canvas").boundingBox())!;
  await page.mouse.click(canvas.x + canvas.width / 2, canvas.y + canvas.height / 2 - 20);
  await expect(viewport(page)).toHaveAttribute("data-painted", "2", { timeout: 30_000 });
});
