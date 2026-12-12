import { mkdirSync, rmSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
const artifacts = fileURLToPath(new URL("../../target/web-e2e/plater-align-to-plate-panel/", import.meta.url));
/** Two cut-prism objects on one plate, one instance each. */
const FIXTURE = "tests/parity/planar-cut/align-front-two-objects.3mf";

const position = (page: Page, axis: "X" | "Y" | "Z") =>
  page.getByRole("textbox", { name: `Position ${axis}`, exact: true });

async function loadFixture(page: Page) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByTestId("import-input").setInputFiles(`${repositoryRoot}${FIXTURE}`);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
}

/** Select the first object (the plate row is first in the object list). */
async function selectFirstObject(page: Page) {
  const row = page.getByTestId("object-list").getByRole("treeitem").nth(1);
  await row.click();
  await expect(row).toHaveAttribute("aria-selected", "true");
  await expect(position(page, "X")).toHaveValue("80.00");
  await expect(position(page, "Y")).toHaveValue("50.00");
}

test.beforeEach(async () => {
  rmSync(artifacts, { recursive: true, force: true });
  mkdirSync(artifacts, { recursive: true });
});

// One instance selected: the panel reference combo drops "Selection" and
// forces plate mode (GizmoObjectManipulation.cpp:966-968), so the align
// buttons align the object to its plate (parent box x from 0.5999).
test("the manipulation panel forces plate alignment for a single instance and aligns it left to the plate", async ({
  page,
}) => {
  test.setTimeout(180_000);
  await loadFixture(page);
  await selectFirstObject(page);

  const reference = page.getByLabel("Align reference", { exact: true });
  await expect(reference).toHaveValue("plate");
  expect(await reference.locator("option").allTextContents()).toEqual(["Plate"]);

  await page.getByRole("button", { name: "Align left", exact: true }).click();
  await expect.poll(async () => position(page, "X").inputValue(), { timeout: 30_000 }).toBe("25.60");
  await expect(position(page, "Y")).toHaveValue("50.00");
  await page.screenshot({ path: `${artifacts}align-left-to-plate.png` });
});

// Same forced plate mode, centre align: the object's centre on Y meets
// the plate centre (136): its union centre is y 50, so it moves +86 and
// the Position field (the scene translation) goes from 50 to 136.
test("the manipulation panel aligns a single instance to the plate centre on Y", async ({ page }) => {
  test.setTimeout(180_000);
  await loadFixture(page);
  await selectFirstObject(page);

  await expect(page.getByLabel("Align reference", { exact: true })).toHaveValue("plate");
  await page.getByRole("button", { name: "Align front-back center", exact: true }).click();
  await expect.poll(async () => position(page, "Y").inputValue(), { timeout: 30_000 }).toBe("136.00");
  await expect(position(page, "X")).toHaveValue("80.00");
  await page.screenshot({ path: `${artifacts}align-centery-to-plate.png` });
});
