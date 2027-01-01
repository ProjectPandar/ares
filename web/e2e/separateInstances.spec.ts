import { readFileSync, rmSync } from "node:fs";
import { basename } from "node:path";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { strFromU8, unzipSync } from "fflate";
import { test } from "./failureDiagnostics";
import { downloadProject } from "./saveProjectSupport";
import { clickCanvas, project, volumeWorldPoint } from "./cameraProjection";
import { uiProbe } from "./platerOpsOracle";

const root = fileURLToPath(new URL("../../", import.meta.url));
const FIXTURE = `${root}tests/parity/planar-cut/separate-instances.3mf`;
const SINGLE = `${root}tests/parity/planar-cut/clone-single.3mf`;
const artifacts = fileURLToPath(new URL("../../target/web-e2e/separate-instances/", import.meta.url));
const menu = (page: Page) => page.getByRole("menu", { name: "Object menu" });
const tree = (page: Page) => page.getByTestId("object-list");
const objectRows = (page: Page) => tree(page).locator(".object-row[data-object-id]");

async function open(page: Page, fixture: string) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByTestId("import-input").setInputFiles(fixture);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
}

function savedParts(path: string) {
  const archive = unzipSync(readFileSync(path));
  const model = strFromU8(archive["3D/3dmodel.model"]);
  const config = strFromU8(archive["Metadata/model_settings.config"]);
  const items = [...model.matchAll(/<item objectid="(\d+)"[^>]*transform="([^"]+)"([^>]*)>/g)].map(
    ([, object, transform, rest]) => ({
      object,
      transform: transform.split(" ").map(Number).slice(9, 12),
      printable: /printable="1"/.test(rest),
    }),
  );
  const names = [...config.matchAll(/<object id="(\d+)"[^>]*>([\s\S]*?)<\/object>/g)].map(
    ([, id, body]) => [id, /<metadata key="name" value="([^"]+)"/.exec(body)?.[1]] as const,
  );
  return { items, names, config };
}

async function saveAs(page: Page, name: string) {
  const path = `${artifacts}${name}`;
  await downloadProject(page, "Save Project as…", path, basename(path));
  return path;
}

test.beforeEach(() => rmSync(artifacts, { recursive: true, force: true }));

test("a single instance row separates as an individual object, ctrl+z restores it, and one instance disables the entry", async ({
  page,
}) => {
  test.setTimeout(300_000);
  await open(page, FIXTURE);
  await tree(page).getByRole("button", { name: "Toggle parts" }).first().click();
  const instance = tree(page)
    .getByRole("treeitem")
    .filter({ hasText: /^Instance 2$/ });
  await expect(instance).toBeVisible();
  await instance.click({ button: "right" });
  const entry = page
    .getByRole("menu", { name: "Instance menu", exact: true })
    .getByRole("menuitem", { name: "Set as An Individual Object", exact: true });
  await expect(entry).toBeEnabled();
  await entry.click();
  await expect.poll(() => objectRows(page).count()).toBe(2);
  await expect(objectRows(page).first()).toContainText("×2");
  await expect(tree(page).getByRole("treeitem").first()).toHaveAttribute("aria-selected", "true");
  await expect(objectRows(page).first()).toHaveAttribute("aria-selected", "false");
  const one = savedParts(await saveAs(page, "one.3mf"));
  expect(one.items).toEqual([
    { object: expect.any(String), transform: [80, 50, 6], printable: true },
    { object: expect.any(String), transform: [107, 77, 6], printable: true },
    { object: expect.any(String), transform: [93.5, 63.5, 6], printable: true },
  ]);
  expect(one.names.map(([, name]) => name)).toEqual(["cut-prism.stl", "cut-prism.stl"]);
  expect(one.config).toContain('<metadata key="wall_loops" value="5"/>');

  await page.keyboard.press("ControlOrMeta+z");
  await expect.poll(() => objectRows(page).count()).toBe(1);
  const third = tree(page)
    .getByRole("treeitem")
    .filter({ hasText: /^Instance 3$/ });
  if ((await third.count()) === 0) await tree(page).getByRole("button", { name: "Toggle parts" }).first().click();
  await expect(third).toBeVisible();
});

test("b all instances of the object split with the object-row entry in the reference order", async ({ page }) => {
  test.setTimeout(300_000);
  await open(page, FIXTURE);
  await objectRows(page).first().click({ button: "right" });
  await menu(page).getByRole("menuitem", { name: "Instances", exact: true }).click();
  const entry = page
    .getByRole("menu", { name: "Instances", exact: true })
    .getByRole("menuitem", { name: "Set as Individual Objects", exact: true });
  await expect(entry).toBeEnabled();
  await entry.click();
  await expect.poll(() => objectRows(page).count()).toBe(3);
  await expect(tree(page).getByRole("treeitem").first()).toHaveAttribute("aria-selected", "true");
  for (const row of await objectRows(page).all()) await expect(row).toHaveAttribute("aria-selected", "false");
  const all = savedParts(await saveAs(page, "all.3mf"));
  expect(all.items).toEqual([
    { object: expect.any(String), transform: [80, 50, 6], printable: true },
    { object: expect.any(String), transform: [107, 77, 6], printable: true },
    { object: expect.any(String), transform: [93.5, 63.5, 6], printable: true },
  ]);
  expect(all.names.map(([, name]) => name)).toEqual(["cut-prism.stl", "cut-prism.stl", "cut-prism.stl"]);
});

test("c the entry is disabled for an object with one instance", async ({ page }) => {
  test.setTimeout(120_000);
  await open(page, SINGLE);
  await objectRows(page).first().click({ button: "right" });
  await menu(page).getByRole("menuitem", { name: "Instances", exact: true }).click();
  const entry = page
    .getByRole("menu", { name: "Instances", exact: true })
    .getByRole("menuitem", { name: "Set as Individual Objects", exact: true });
  await expect(entry).toBeDisabled();
});

test("d canvas right click on a middle copy separates that individual instance", async ({ page }) => {
  test.setTimeout(300_000);
  await open(page, FIXTURE);
  const probe = await uiProbe(page);
  const instance = probe.objects[0].instances[1].matrix;
  const volume = probe.objects[0].volumes[0].matrix;
  const point = volumeWorldPoint(instance, volume);
  await clickCanvas(page, await project(page, point), "right");
  await menu(page).getByRole("menuitem", { name: "Instances", exact: true }).click();
  const entry = page
    .getByRole("menu", { name: "Instances", exact: true })
    .getByRole("menuitem", { name: "Set as An Individual Object", exact: true });
  await expect(entry).toBeEnabled();
  await entry.click();
  await expect.poll(() => objectRows(page).count()).toBe(2);
  await expect(objectRows(page).first()).toContainText("×2");
  const one = savedParts(await saveAs(page, "canvas-one.3mf"));
  expect(one.items.map((item) => item.transform)).toEqual([
    [80, 50, 6],
    [107, 77, 6],
    [93.5, 63.5, 6],
  ]);
  expect(one.items.every((item) => item.printable)).toBe(true);
});
