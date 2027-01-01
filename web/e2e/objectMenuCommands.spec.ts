import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { holdReplies, installReplyHold, releaseReplies } from "./replyHold";
import { clickCanvas, project, volumeWorldPoint } from "./cameraProjection";
import { importAppFixture, openApp, uiProbe } from "./platerOpsOracle";

const root = fileURLToPath(new URL("../../", import.meta.url));
const FIXTURE = "tests/parity/object-menu-commands/two-objects.3mf";
const fixture = () => new Uint8Array(readFileSync(`${root}${FIXTURE}`));
const list = (page: Page) => page.getByTestId("object-list");
const objectRows = (page: Page) => list(page).locator(".object-row[data-object-id]");
const objectMenu = (page: Page) => page.getByRole("menu", { name: "Object menu", exact: true });

async function load(page: Page) {
  await openApp(page);
  await importAppFixture(page, "two-objects.3mf", fixture());
  await expect(objectRows(page)).toHaveCount(2);
}

test("the second object's Printable, Mirror X, Center and Delete change only the second object", async ({ page }) => {
  test.setTimeout(300_000);
  await load(page);
  const initial = await uiProbe(page);
  expect(initial.objects).toHaveLength(2);
  expect(initial.objects[1]!.instances).toHaveLength(2);
  expect(initial.objects[1]!.volumes).toHaveLength(2);
  const firstMatrix = initial.objects[0]!.instances[0]!.matrix;
  const secondMatrix = initial.objects[1]!.instances[0]!.matrix;

  // Mirror X from the second object's menu.
  await objectRows(page).nth(1).click({ button: "right" });
  await objectMenu(page).getByRole("menuitem", { name: "Transform", exact: true }).click();
  await page
    .getByRole("menu", { name: "Transform", exact: true })
    .getByRole("menuitem", { name: "Along X Axis", exact: true })
    .click();
  await expect.poll(async () => (await uiProbe(page)).objects[1]!.instances[0]!.matrix[0]).not.toBe(secondMatrix[0]);
  let probe = await uiProbe(page);
  expect(probe.objects[0]!.instances[0]!.matrix).toEqual(firstMatrix);

  // Center the second object.
  await objectRows(page).nth(1).click({ button: "right" });
  await objectMenu(page).getByRole("menuitem", { name: "Center", exact: true }).click();
  await expect.poll(async () => (await uiProbe(page)).objects[1]!.instances[0]!.matrix[12]).not.toBe(secondMatrix[12]);
  probe = await uiProbe(page);
  expect(probe.objects[0]!.instances[0]!.matrix).toEqual(firstMatrix);

  // Printable on the second object.
  await objectRows(page).nth(1).click({ button: "right" });
  await objectMenu(page)
    .getByRole("menuitemcheckbox", { name: /Printable/ })
    .click();
  await expect.poll(async () => (await uiProbe(page)).objects[1]!.instances[0]!.printable).toBe(false);
  probe = await uiProbe(page);
  expect(probe.objects[0]!.instances[0]!.printable).toBe(true);

  // Delete the second object; the first stays.
  await objectRows(page).nth(1).click({ button: "right" });
  await objectMenu(page).getByRole("menuitem", { name: "Delete", exact: true }).click();
  await expect.poll(async () => (await uiProbe(page)).objects.length).toBe(1);
  probe = await uiProbe(page);
  expect(probe.objects[0]!.name).toBe(initial.objects[0]!.name);
  expect(probe.objects[0]!.instances[0]!.matrix).toEqual(firstMatrix);
});

test("Delete in the second object's part menu removes one part and keeps the object", async ({ page }) => {
  test.setTimeout(300_000);
  await load(page);
  const before = await uiProbe(page);
  await objectRows(page).nth(0).getByRole("button", { name: "Toggle parts" }).click();
  await objectRows(page).nth(1).getByRole("button", { name: "Toggle parts" }).click();
  const partRows = list(page)
    .locator(".object-row.object-part")
    .filter({ hasText: /base-box\.stl|overlay-box\.stl/ });
  await expect(partRows).toHaveCount(4);
  await partRows.nth(2).click({ button: "right" });
  await objectMenu(page).getByRole("menuitem", { name: "Delete", exact: true }).click();
  await expect.poll(async () => (await uiProbe(page)).objects[1]!.volumes.length).toBe(1);
  const probe = await uiProbe(page);
  expect(probe.objects).toHaveLength(2);
  expect(probe.objects[0]!.volumes).toHaveLength(2);
  expect(probe.objects[0]!.instances[0]!.matrix).toEqual(before.objects[0]!.instances[0]!.matrix);
  expect(probe.objects[1]!.instances).toHaveLength(2);
});

test("Delete on a copy removes one copy, not the object", async ({ page }) => {
  test.setTimeout(300_000);
  await load(page);
  const before = await uiProbe(page);
  const instance = before.objects[1]!.instances[1]!;
  const volume = before.objects[1]!.volumes[0]!;
  const point = volumeWorldPoint(instance.matrix, volume.matrix);
  await clickCanvas(page, await project(page, point), "right");
  await expect(objectMenu(page)).toBeVisible();
  await objectMenu(page).getByRole("menuitem", { name: "Delete", exact: true }).click();
  await expect.poll(async () => (await uiProbe(page)).objects[1]!.instances.length).toBe(1);
  const probe = await uiProbe(page);
  expect(probe.objects).toHaveLength(2);
  expect(probe.objects[0]!.instances).toHaveLength(1);
  expect(probe.objects[0]!.instances[0]!.matrix).toEqual(before.objects[0]!.instances[0]!.matrix);
});

test("while slicing Delete, Clone and Mirror are disabled", async ({ page }) => {
  test.setTimeout(300_000);
  await page.addInitScript(installReplyHold, "platerSliceWithProfiles");
  await load(page);
  await holdReplies(page);
  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slicing");
  await objectRows(page).nth(1).click({ button: "right" });
  const menu = objectMenu(page);
  await expect(menu).toBeVisible();
  await expect(menu.getByRole("menuitem", { name: "Delete", exact: true })).toBeDisabled();
  await expect(menu.getByRole("menuitem", { name: "Clone", exact: true })).toBeDisabled();
  await menu.getByRole("menuitem", { name: "Transform", exact: true }).click();
  await expect(
    page
      .getByRole("menu", { name: "Transform", exact: true })
      .getByRole("menuitem", { name: "Along X Axis", exact: true }),
  ).toBeDisabled();
  await releaseReplies(page);
});

test("Edit Process Settings only switches the Objects scope on", async ({ page }) => {
  test.setTimeout(300_000);
  await load(page);
  await objectRows(page).nth(0).click();
  const objectsButton = page.getByRole("button", { name: "Object process settings", exact: true });
  await expect(objectsButton).toHaveAttribute("aria-pressed", "false");
  await objectRows(page).nth(0).click({ button: "right" });
  await objectMenu(page).getByRole("menuitem", { name: "Edit Process Settings", exact: true }).click();
  await expect(objectsButton).toHaveAttribute("aria-pressed", "true");
  await objectRows(page).nth(0).click({ button: "right" });
  await objectMenu(page).getByRole("menuitem", { name: "Edit Process Settings", exact: true }).click();
  await expect(objectsButton).toHaveAttribute("aria-pressed", "true");
});
