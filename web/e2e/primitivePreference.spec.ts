import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { FIRST_RUN_CONFIG, test } from "./failureDiagnostics";
import { shownTab } from "./shownTab";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
const FIXTURE = "tests/parity/custom-gcode-overview/two-plates.3mf";
const primitiveMenu = (page: Page) => page.getByRole("menu", { name: "Add Primitive", exact: true });

async function openPrimitive(page: Page, name: string) {
  const box = (await shownTab(page).getByTestId("viewport").locator("canvas").boundingBox())!;
  await page.mouse.click(box.x + box.width * 0.25, box.y + box.height * 0.25);
  await page.mouse.click(box.x + box.width * 0.25, box.y + box.height * 0.25, { button: "right" });
  const menu = page.getByRole("menu", { name: "Default menu", exact: true });
  await menu.getByRole("menuitem", { name: "Add Primitive", exact: true }).click();
  await primitiveMenu(page).getByRole("menuitem", { name, exact: true }).click();
}

async function preferences(page: Page) {
  await page.keyboard.press("Control+p");
  const dialog = page.getByRole("dialog", { name: "Preferences", exact: true });
  await dialog.getByRole("tab", { name: "Control", exact: true }).click();
  return dialog;
}

test("Show options when adding a primitive controls the size dialog, with the original fields and mm units", async ({
  page,
}) => {
  test.setTimeout(300_000);
  await page.addInitScript(
    (config) => {
      localStorage.setItem("ares.config", JSON.stringify(config));
    },
    { ...FIRST_RUN_CONFIG, useInches: true },
  );
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  let dialog = await preferences(page);
  const checkbox = dialog.getByRole("checkbox", { name: "Show options when adding a primitive", exact: true });
  await expect(checkbox).toBeChecked();
  await expect(checkbox).toHaveAttribute(
    "title",
    "If enabled, a dialog asks for the dimensions of a primitive shape before it is added.",
  );
  await checkbox.uncheck();
  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0);

  await page.getByTestId("import-input").setInputFiles(`${repositoryRoot}${FIXTURE}`);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  const tree = page.getByTestId("object-list");
  await tree.getByRole("treeitem", { name: /^Plate 1\b/ }).click({ button: "right" });
  await page
    .getByRole("menu", { name: "Plate menu" })
    .getByRole("menuitem", { name: "Delete All", exact: true })
    .click();
  await openPrimitive(page, "Cube");
  await expect(page.getByRole("dialog", { name: "Cube", exact: true })).toHaveCount(0);
  await expect(page.getByTestId("object-count")).toHaveText("2");

  dialog = await preferences(page);
  await dialog.getByRole("checkbox", { name: "Show options when adding a primitive", exact: true }).check();
  await page.keyboard.press("Escape");
  await openPrimitive(page, "Cylinder");
  const cylinder = page.getByRole("dialog", { name: "Cylinder", exact: true });
  await expect(cylinder).toBeVisible();
  await expect(cylinder.getByRole("textbox", { name: "Diameter", exact: true })).toHaveValue("22");
  await expect(cylinder.getByRole("textbox", { name: "Height", exact: true })).toHaveValue("22");
  await expect(cylinder).toContainText("mm");
});
