// Object menu Copy/Paste Process Settings (`GUI_ObjectList.cpp:1398-1494`,
// `GUI_Factories.cpp:2529-2544`).
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { importAppFixture, openApp } from "./platerOpsOracle";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
const TWO = "tests/parity/prepare-object-support/two-overhangs.3mf";
const list = (page: Page) => page.getByTestId("object-list");

test("Copy/Paste Process Settings menu entries follow the clipboard item kind", async ({ page }) => {
  test.setTimeout(300_000);
  await openApp(page);
  await importAppFixture(page, "two-overhangs.3mf", new Uint8Array(readFileSync(`${repositoryRoot}${TWO}`)));
  await list(page).getByText("Support target", { exact: true }).click({ button: "right" });
  let menu = page.getByRole("menu", { name: "Object menu" });
  await expect(menu.getByRole("menuitem", { name: "Copy Process Settings", exact: true })).toBeEnabled();
  await expect(menu.getByRole("menuitem", { name: "Paste Process Settings", exact: true })).toBeDisabled();
  await menu.getByRole("menuitem", { name: "Copy Process Settings", exact: true }).click();

  await list(page).getByText("Support control", { exact: true }).click({ button: "right" });
  menu = page.getByRole("menu", { name: "Object menu" });
  const paste = menu.getByRole("menuitem", { name: "Paste Process Settings", exact: true });
  await expect(paste).toBeEnabled();
  await paste.click();
  await expect(menu).toHaveCount(0);

  await list(page).getByText("Support control", { exact: true }).click({ button: "right" });
  menu = page.getByRole("menu", { name: "Object menu" });
  await expect(menu.getByRole("menuitem", { name: "Paste Process Settings", exact: true })).toBeEnabled();
  await page.keyboard.press("Escape");
});
