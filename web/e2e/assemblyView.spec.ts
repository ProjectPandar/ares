import { fileURLToPath } from "node:url";
import { expect } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { openProject } from "./mixedFilamentProject";
import { discardProject } from "./projectDrop";
import { readFileSync } from "node:fs";
import { strFromU8, unzipSync } from "fflate";

const MULTI = fileURLToPath(
  new URL("../../tests/parity/belt-placement/ir3-v2-multipart-three-parts-one-slot.3mf", import.meta.url),
);
const CUBE = fileURLToPath(new URL("../../tests/parity/cube10.stl", import.meta.url));
const ASSEMBLED = fileURLToPath(
  new URL("../../tests/parity/filament-group-flush-context/x2d_pla_three_objects_default_purge.3mf", import.meta.url),
);

test("assembled project draws parts at assembleTransform and Return restores plater controls", async ({ page }) => {
  await openProject(page, ASSEMBLED);
  const button = page.getByRole("button", { name: "Assembly View", exact: true });
  await expect(button).toBeEnabled();
  await button.click();
  await expect(page.getByRole("button", { name: "Return", exact: true })).toBeVisible();
  await expect(page.getByTestId("plater-toolbar")).toHaveCount(0);
  await expect(page.getByTestId("viewport").first()).toHaveAttribute("data-assemble-view", "on");
  const assembly = JSON.parse((await page.getByTestId("viewport").first().getAttribute("data-assembly")) ?? "[]");
  const xml = strFromU8(unzipSync(readFileSync(ASSEMBLED))["Metadata/model_settings.config"]);
  const expected = [...xml.matchAll(/<assemble_item[^>]*transform="([^"]+)"/g)].map((match) => {
    const values = match[1]
      .split(/\s+/)
      .map(Number)
      .map((value) => Number(value.toFixed(5)));
    return [
      values[0],
      values[1],
      values[2],
      0,
      values[3],
      values[4],
      values[5],
      0,
      values[6],
      values[7],
      values[8],
      0,
      values[9],
      values[10],
      values[11],
      1,
    ];
  });
  expect(assembly.length).toBe(expected.length);
  for (const [index, part] of assembly.entries()) {
    expect(part.matrix.map((value: number) => Number(value.toFixed(5)))).toEqual(expected[index]);
  }
  await page.getByRole("button", { name: "Return", exact: true }).click();
  await expect(page.getByTestId("plater-toolbar")).toBeVisible();
  await expect(page.getByTestId("viewport").first()).toHaveAttribute("data-assemble-view", "off");
  await expect(page.getByRole("button", { name: "Assembly View", exact: true })).toBeEnabled();
});

test("two-part object enables Assembly View", async ({ page }) => {
  await openProject(page, MULTI);
  await expect(page.getByRole("button", { name: "Assembly View", exact: true })).toBeEnabled();
});

test("a single cube does not enable Assembly View", async ({ page }) => {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(CUBE);
  await expect(page.getByRole("button", { name: "Assembly View", exact: true })).toBeDisabled();
});

test("New Project switches Assembly View off", async ({ page }) => {
  await openProject(page, MULTI);
  await page.getByRole("button", { name: "Assembly View", exact: true }).click();
  await expect(page.getByTestId("viewport").first()).toHaveAttribute("data-assemble-view", "on");
  await page.getByRole("button", { name: "File", exact: true }).click();
  await page.getByRole("menuitem", { name: "New Project", exact: true }).click();
  await discardProject(page);
  await expect(page.getByTestId("viewport").first()).toHaveAttribute("data-assemble-view", "off");
});

test("Delete All switches Assembly View off", async ({ page }) => {
  await openProject(page, MULTI);
  await page.getByRole("button", { name: "Assembly View", exact: true }).click();
  await expect(page.getByTestId("viewport").first()).toHaveAttribute("data-assemble-view", "on");
  await page.getByRole("button", { name: "Edit", exact: true }).click();
  await page.getByRole("menuitem", { name: "Delete All", exact: true }).click();
  await expect(page.getByTestId("viewport").first()).toHaveAttribute("data-assemble-view", "off");
});

test("assembly selection mode reads Object and Part from the control bar", async ({ page }) => {
  await openProject(page, MULTI);
  await page.getByRole("button", { name: "Assembly View", exact: true }).click();
  const mode = page.getByRole("combobox", { name: "Selection Mode", exact: true });
  await expect(mode).toHaveValue("object");
  await mode.selectOption("part");
  await expect(mode).toHaveValue("part");
  await page.getByRole("button", { name: "Return", exact: true }).click();
  await expect(page.getByTestId("viewport").first()).toHaveAttribute("data-assemble-view", "off");
});
