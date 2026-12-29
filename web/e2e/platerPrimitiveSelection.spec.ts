import { mkdirSync, rmSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { shownTab } from "./shownTab";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
const artifacts = fileURLToPath(new URL("../../target/web-e2e/plater-primitive-selection/", import.meta.url));
const FIXTURE = "tests/parity/custom-gcode-overview/two-plates.3mf";

test("plate row right click selects the plate and clears the object selection before Add Primitive", async ({
  page,
}) => {
  test.setTimeout(300_000);
  rmSync(artifacts, { recursive: true, force: true });
  mkdirSync(artifacts, { recursive: true });
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByTestId("import-input").setInputFiles(`${repositoryRoot}${FIXTURE}`);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  const objectList = page.getByTestId("object-list");
  const plate2 = objectList.getByRole("treeitem", { name: /^Plate 2\b/ });
  await objectList.locator(".object-row[data-object-id]").first().click();
  await expect(plate2).toHaveAttribute("aria-selected", "false");
  await plate2.click({ button: "right" });
  const plateMenu = page.getByRole("menu", { name: "Plate menu", exact: true });
  await expect(plateMenu).toBeVisible();
  await plateMenu.getByRole("menuitem", { name: "Add Primitive", exact: true }).click();
  const primitiveMenu = page.getByRole("menu", { name: "Add Primitive", exact: true });
  await primitiveMenu.getByRole("menuitem", { name: "Cube", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "Cube", exact: true });
  await expect(dialog).toBeVisible();
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await expect(plate2).toHaveAttribute("aria-selected", "true");
  const cubeRow = objectList.locator(".object-row[data-object-id]").filter({ hasText: "Cube" });
  await expect(cubeRow).toBeVisible();
  await expect(cubeRow).toHaveAttribute("aria-selected", "true");
  const probe = JSON.parse((await shownTab(page).locator(".viewport").getAttribute("data-instances"))!) as {
    probe: { objects: { id: number; name: string }[]; plates: { instances: number[][] }[] };
  };
  const cube = probe.probe.objects.find(({ name }) => name === "Cube");
  expect(cube).toBeDefined();
  const cubeIndex = probe.probe.objects.findIndex(({ id }) => id === cube!.id);
  expect(probe.probe.plates[1].instances).toContainEqual([cubeIndex, 0]);
  expect(probe.probe.plates[0].instances).not.toContainEqual([cubeIndex, 0]);
});
