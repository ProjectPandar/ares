import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { importAppFixture, openApp } from "./platerOpsOracle";

const root = fileURLToPath(new URL("../../", import.meta.url));
const COMBINED = "tests/parity/byobject-perobject-multi-copy-brim/combined-brim.3mf";
const list = (page: Page) => page.getByTestId("object-list");

test("a phone tap opens the submenu and its rows fit", async ({ page }) => {
  test.setTimeout(300_000);
  await openApp(page);
  await importAppFixture(page, "combined-brim.3mf", new Uint8Array(readFileSync(`${root}${COMBINED}`)));
  await list(page).locator(".object-row[data-object-id]").first().tap({ button: "right" });
  const menu = page.getByRole("menu", { name: "Object menu", exact: true });
  await menu.getByRole("menuitem", { name: "Instances", exact: true }).tap();
  const submenu = page.getByRole("menu", { name: "Instances", exact: true });
  await expect(submenu).toBeVisible();
  const box = await submenu.boundingBox();
  expect(box!.width).toBeLessThanOrEqual(390);
  expect(box!.height).toBeGreaterThan(0);
  const row = await submenu.getByRole("menuitem").first().boundingBox();
  expect(row!.height).toBeGreaterThanOrEqual(44);
  await expect(submenu.getByRole("menuitem", { name: "Set as An Individual Object", exact: true })).toBeVisible();
});
