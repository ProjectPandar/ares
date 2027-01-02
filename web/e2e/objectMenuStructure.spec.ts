import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Locator, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { importAppFixture, openApp } from "./platerOpsOracle";

const root = fileURLToPath(new URL("../../", import.meta.url));
const COMBINED = "tests/parity/byobject-perobject-multi-copy-brim/combined-brim.3mf";
const PAINTED = "tests/parity/painted-beam/painted-split-beam-on.3mf";
const list = (page: Page) => page.getByTestId("object-list");

const OBJECT = [
  "Rename",
  "Clone",
  "Instances",
  "-",
  "Center",
  "Drop",
  "Transform",
  "Align/Distribute",
  "Modify",
  "-",
  "Delete",
  "-",
  "Add Part",
  "Add Negative Part",
  "Add Modifier",
  "Add Support Blocker",
  "Add Support Enforcer",
  "Add Precise Seam",
  "Height Range Modifier",
  "Printable",
  "Auto Drop",
  "-",
  "Edit Process Settings",
  "Copy Process Settings",
  "Paste Process Settings",
  "Edit in Parameter Table",
  "-",
  "More",
];
const PART = [
  "Rename",
  "Center",
  "Drop",
  "Transform",
  "Align/Distribute",
  "Modify",
  "-",
  "Delete",
  "-",
  "Change Type",
  "Change Filament",
  "-",
  "Edit Process Settings",
  "Copy Process Settings",
  "Paste Process Settings",
  "Edit in Parameter Table",
  "-",
  "More",
];
const SELECTION = [
  "Assemble",
  "-",
  "Center",
  "Drop",
  "Transform",
  "Align/Distribute",
  "Fix Model",
  "-",
  "Delete",
  "-",
  "Printable",
  "Auto Drop",
  "-",
  "Edit Process Settings",
  "Copy Process Settings",
  "Paste Process Settings",
  "-",
  "More",
];

async function rows(menu: Locator) {
  return menu
    .locator(
      ":scope > [role=menuitem], :scope > [role=menuitemcheckbox], :scope > .context-menu-label, :scope > [role=none] > [role=menuitem], :scope > [role=none] > [role=menuitemcheckbox], :scope > [role=separator]",
    )
    .evaluateAll((nodes) =>
      nodes.map((node) =>
        node.getAttribute("role") === "separator"
          ? "-"
          : node.classList.contains("context-menu-label")
            ? (node.textContent ?? "").trim()
            : (node.querySelector(".menu-label")?.textContent ?? node.getAttribute("aria-label") ?? "").trim(),
      ),
    );
}

async function openObjectMenu(page: Page) {
  await openApp(page);
  await importAppFixture(page, "combined-brim.3mf", new Uint8Array(readFileSync(`${root}${COMBINED}`)));
  await list(page).locator(".object-row[data-object-id]").first().click({ button: "right" });
  return page.getByRole("menu", { name: "Object menu", exact: true });
}

test("object, part, selection and instance menus show the original rows and separators in order", async ({ page }) => {
  test.setTimeout(300_000);
  const objectMenu = await openObjectMenu(page);
  expect(await rows(objectMenu)).toEqual(OBJECT);
  await page.keyboard.press("Escape");

  await openApp(page);
  await importAppFixture(page, "painted-split-beam-on.3mf", new Uint8Array(readFileSync(`${root}${PAINTED}`)));
  const row = list(page).locator(".object-row[data-object-id]").first();
  if ((await list(page).locator(".object-part").count()) === 0)
    await row.getByRole("button", { name: "Toggle parts" }).click();
  await list(page)
    .locator(".object-row.object-part")
    .filter({ hasText: "base-box.stl" })
    .first()
    .click({ button: "right" });
  expect(await rows(page.getByRole("menu", { name: "Object menu", exact: true }))).toEqual(PART);
  await page.keyboard.press("Escape");

  await openApp(page);
  await importAppFixture(page, "combined-brim.3mf", new Uint8Array(readFileSync(`${root}${COMBINED}`)));
  const objects = list(page).locator(".object-row[data-object-id]");
  await objects.nth(0).click();
  await objects.nth(1).click({ modifiers: ["Control"] });
  await objects.nth(1).click({ button: "right" });
  expect(await rows(page.getByRole("menu", { name: "Object menu", exact: true }))).toEqual(SELECTION);
  await page.keyboard.press("Escape");

  await openApp(page);
  await importAppFixture(page, "combined-brim.3mf", new Uint8Array(readFileSync(`${root}${COMBINED}`)));
  await list(page).locator(".object-row[data-object-id]").first().getByRole("button", { name: "Toggle parts" }).click();
  await list(page).getByRole("treeitem", { name: "Instance 2", exact: true }).click({ button: "right" });
  expect(await rows(page.getByRole("menu", { name: "Instance menu", exact: true }))).toEqual([
    "Set as An Individual Object",
  ]);
});

test("Instances, Transform, Modify and More open as submenus with the original rows", async ({ page }) => {
  test.setTimeout(300_000);
  const menu = await openObjectMenu(page);
  for (const [label, expected] of [
    [
      "Instances",
      [
        "Add instance",
        "Remove instance",
        "Set number of instances...",
        "Fill bed with copies",
        "Fill bed with instances...",
        "-",
        "Set as Individual Objects",
      ],
    ],
    [
      "Transform",
      [
        "Mirror:",
        "Along X Axis",
        "Along Y Axis",
        "Along Z Axis",
        "-",
        "Scale to build volume",
        "-",
        "Convert from Inches",
        "Convert from Meters",
      ],
    ],
    [
      "Modify",
      ["Split:", "To Objects", "To Parts", "-", "Simplify Model", "Subdivision mesh (Lost color)", "-", "Fix Model"],
    ],
    ["More", ["Replace 3D file...", "Replace all with 3D files...", "Export as one STL...", "Export as one DRC..."]],
  ] as const) {
    await menu.getByRole("menuitem", { name: label, exact: true }).click();
    expect(await rows(page.getByRole("menu", { name: label, exact: true }))).toEqual(expected);
    await page.keyboard.press("Escape");
  }
});

test("keyboard ArrowRight opens a submenu, ArrowLeft and Escape close only the submenu", async ({ page }) => {
  test.setTimeout(300_000);
  const menu = await openObjectMenu(page);
  const instances = menu.getByRole("menuitem", { name: "Instances", exact: true });
  await instances.focus();
  await page.keyboard.press("ArrowRight");
  await expect(page.getByRole("menu", { name: "Instances", exact: true })).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(page.getByRole("menu", { name: "Instances", exact: true })).toHaveCount(0);
  await expect(menu).toBeVisible();
  await instances.focus();
  await page.keyboard.press("ArrowRight");
  await expect(page.getByRole("menu", { name: "Instances", exact: true })).toBeVisible();
  await page.keyboard.press("ArrowLeft");
  await expect(page.getByRole("menu", { name: "Instances", exact: true })).toHaveCount(0);
  await expect(menu).toBeVisible();
});

test("single part menu orders Change Type, Precise Seam Type and Change Filament and has no Auto Drop", async ({
  page,
}) => {
  test.setTimeout(300_000);
  await openApp(page);
  await importAppFixture(page, "painted-split-beam-on.3mf", new Uint8Array(readFileSync(`${root}${PAINTED}`)));
  const row = list(page).locator(".object-row[data-object-id]").first();
  if ((await list(page).locator(".object-row.object-part").count()) === 0)
    await row.getByRole("button", { name: "Toggle parts" }).click();
  const part = list(page).locator(".object-row.object-part").filter({ hasText: "base-box.stl" }).first();
  await part.click({ button: "right" });
  const change = page.getByRole("menu", { name: "Object menu", exact: true });
  await change.getByRole("menuitem", { name: "Change Type", exact: true }).click();
  await page
    .getByRole("menu", { name: "Change Type", exact: true })
    .getByRole("menuitemcheckbox", { name: "Precise Seam", exact: true })
    .click();
  await part.click({ button: "right" });
  const menu = page.getByRole("menu", { name: "Object menu", exact: true });
  const labels = await rows(menu);
  expect(labels).not.toContain("Auto Drop");
  expect(labels.indexOf("Change Type")).toBeLessThan(labels.indexOf("Precise Seam Type"));
  expect(labels.indexOf("Precise Seam Type")).toBeLessThan(labels.indexOf("Change Filament"));
  await page.keyboard.press("Escape");
});

test("several parts put Auto Drop after Change Type and keep Split and Fix Model in Modify", async ({ page }) => {
  test.setTimeout(300_000);
  await openApp(page);
  await importAppFixture(page, "painted-split-beam-on.3mf", new Uint8Array(readFileSync(`${root}${PAINTED}`)));
  const row = list(page).locator(".object-row[data-object-id]").first();
  if ((await list(page).locator(".object-row.object-part").count()) === 0)
    await row.getByRole("button", { name: "Toggle parts" }).click();
  const parts = list(page)
    .locator(".object-row.object-part")
    .filter({ hasText: /base-box\.stl|overlay-box\.stl/ });
  await expect(parts).toHaveCount(2);
  await parts.nth(0).click();
  await parts.nth(1).click({ modifiers: ["Control"] });
  await parts.nth(1).click({ button: "right" });
  const menu = page.getByRole("menu", { name: "Object menu", exact: true });
  expect(await rows(menu)).toEqual([
    "Center",
    "Drop",
    "Transform",
    "Align/Distribute",
    "Modify",
    "-",
    "Delete",
    "-",
    "Set Filament for selected items",
    "Change Type",
    "Auto Drop",
    "-",
    "Edit Process Settings",
    "Copy Process Settings",
    "Paste Process Settings",
    "-",
    "More",
  ]);
  await expect(menu.getByRole("menuitem", { name: "Align/Distribute", exact: true })).toBeEnabled();
  await expect(menu.getByRole("menuitemcheckbox", { name: /Auto Drop/ })).toBeVisible();
  await menu.getByRole("menuitem", { name: "Modify", exact: true }).click();
  const modify = page.getByRole("menu", { name: "Modify", exact: true });
  expect(await rows(modify)).toEqual(["Split:", "To Objects", "To Parts", "-", "Fix Model"]);
  await expect(modify.getByRole("menuitem", { name: "To Objects", exact: true })).toBeDisabled();
  await expect(modify.getByRole("menuitem", { name: "To Parts", exact: true })).toBeDisabled();
});

test("More counts the parts of every selected copy for Replace 3D file and Replace all", async ({ page }) => {
  test.setTimeout(300_000);
  await openApp(page);
  await importAppFixture(
    page,
    "one-part-two-copies.3mf",
    new Uint8Array(readFileSync(`${root}tests/parity/object-menu-commands/one-part-two-copies.3mf`)),
  );
  await list(page).locator(".object-row[data-object-id]").first().click({ button: "right" });
  const menu = page.getByRole("menu", { name: "Object menu", exact: true });
  await menu.getByRole("menuitem", { name: "More", exact: true }).click();
  const more = page.getByRole("menu", { name: "More", exact: true });
  await expect(more.getByRole("menuitem", { name: "Replace 3D file...", exact: true })).toBeDisabled();
  await expect(more.getByRole("menuitem", { name: "Replace all with 3D files...", exact: true })).toBeEnabled();
});
